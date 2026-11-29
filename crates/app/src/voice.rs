use std::collections::VecDeque;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, Sender, TryRecvError, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use capture::mixer::{LiveAudio, RATE};
use sha2::{Digest, Sha256};
use utter::{Model, Recognizer};

use crate::service::QuickSave;
use crate::voice_samples::{self, Kind};

const MODEL_URL: &str = "https://alphacephei.com/vosk/models/vosk-model-small-en-us-0.15.zip";
const MODEL_SHA256: &str = "30f26242c4eb449f948e42cb302dd7a686cb29a3423a8367f99ff41780942498";
const MODEL_NAME: &str = "vosk-model-small-en-us-0.15";
const MODEL_RATE: u32 = 16_000;
const UNKNOWN_TOKEN: &str = "[unk]";
const MAX_COMMAND_WORDS: usize = 12;
const UNKNOWN_COST: f32 = 0.0;

enum Cmd {
    Listen(Option<(String, Vec<String>)>),
    ByHand,
}

pub struct Voice {
    tx: Sender<Cmd>,
    collect: Arc<AtomicBool>,
    heard: Receiver<bool>,
    wanted: Option<(String, Vec<String>)>,
    pending: Option<(String, Vec<String>)>,
    pending_since: Option<Instant>,
    pub problem: Arc<Mutex<Option<String>>>,
}

impl Voice {
    pub fn new(quick: QuickSave, live: Arc<LiveAudio>, ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        let (heard_tx, heard) = channel();
        let problem = Arc::new(Mutex::new(None));
        let worker_problem = problem.clone();
        let collect = Arc::new(AtomicBool::new(false));
        let worker_collect = collect.clone();
        std::thread::Builder::new()
            .name("voice-command".into())
            .spawn(move || {
                crate::video::lower_priority();
                run(rx, heard_tx, quick, live, ctx, worker_problem, worker_collect);
            })
            .expect("spawn voice command thread");
        Self { tx, collect, heard, wanted: None, pending: None, pending_since: None, problem }
    }

    pub fn listen(&mut self, mic: Option<&str>, commands: &str) {
        let commands = parse_commands(commands);
        let candidate = mic.filter(|_| !commands.is_empty()).map(|mic| (mic.to_owned(), commands));
        if candidate == self.wanted {
            self.pending = None;
            self.pending_since = None;
            return;
        }
        if let (Some((active_mic, _)), Some((next_mic, _))) = (&self.wanted, &candidate) {
            if active_mic == next_mic {
                if self.pending.as_ref() != candidate.as_ref() {
                    self.pending = candidate;
                    self.pending_since = Some(Instant::now());
                    return;
                }
                if self.pending_since.is_some_and(|at| at.elapsed() < Duration::from_millis(700)) {
                    return;
                }
            }
        }
        self.pending = None;
        self.pending_since = None;
        self.wanted = candidate.clone();
        let _ = self.tx.send(Cmd::Listen(candidate));
    }

    pub fn collect(&self, on: bool) {
        self.collect.store(on, Ordering::Relaxed);
    }

    pub fn saved_by_hand(&self) {
        if self.collect.load(Ordering::Relaxed) {
            let _ = self.tx.send(Cmd::ByHand);
        }
    }

    pub fn heard(&self) -> usize {
        self.heard.try_iter().filter(|saved| *saved).count()
    }
}

fn parse_commands(input: &str) -> Vec<String> {
    let mut commands: Vec<String> = Vec::new();
    for line in input.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let command = normalized(line);
        if command.chars().count() <= 80
            && command.split_whitespace().count() <= 12
            && !command.is_empty()
            && !commands.iter().any(|seen| seen == &command)
        {
            commands.push(command);
        }
        if commands.len() == 32 {
            break;
        }
    }
    commands
}

fn normalized(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric() || c.is_whitespace()).flat_map(char::to_lowercase).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn commands_with_unknown(commands: &[String]) -> Vec<String> {
    let mut grammar = commands.to_vec();
    for words in 1..=MAX_COMMAND_WORDS {
        grammar.push(std::iter::repeat_n(UNKNOWN_TOKEN, words).collect::<Vec<_>>().join(" "));
    }
    grammar
}

fn is_configured_command(transcript: &str, commands: &[String]) -> bool {
    if transcript.split_whitespace().any(|word| word == UNKNOWN_TOKEN) {
        return false;
    }
    let transcript = normalized(transcript);
    commands.iter().any(|command| command == &transcript)
}

fn recognized_text(result: &str) -> Option<String> {
    serde_json::from_str::<serde_json::Value>(result)
        .ok()?
        .get("text")?
        .as_str()
        .map(str::to_owned)
}

fn run(
    rx: Receiver<Cmd>,
    heard: Sender<bool>,
    quick: QuickSave,
    live: Arc<LiveAudio>,
    ctx: egui::Context,
    problem: Arc<Mutex<Option<String>>>,
    collect: Arc<AtomicBool>,
) {
    loop {
        let (mic, commands) = match rx.recv() {
            Ok(Cmd::Listen(Some(config))) => config,
            Ok(Cmd::ByHand | Cmd::Listen(None)) => continue,
            Err(_) => return,
        };
        let model = match load_model() {
            Ok(model) => model,
            Err(error) => {
                eprintln!("voice: {error}");
                *problem.lock().unwrap() = Some(error);
                continue;
            }
        };
        *problem.lock().unwrap() = None;
        run_listening(&rx, &heard, quick.clone(), live.clone(), ctx.clone(), problem.clone(), collect.clone(), model, mic, commands);
    }
}

fn run_listening(
    rx: &Receiver<Cmd>, heard: &Sender<bool>, quick: QuickSave, live: Arc<LiveAudio>, ctx: egui::Context,
    problem: Arc<Mutex<Option<String>>>, collect: Arc<AtomicBool>, model: Model, mut mic: String, mut commands: Vec<String>,
) {
    let mut listening = match build_listener(&model, &live, collect.clone(), mic.clone(), commands.clone()) {
        Ok(listener) => listener,
        Err(error) => { *problem.lock().unwrap() = Some(error); return; }
    };
    loop {
        match rx.try_recv() {
            Ok(Cmd::ByHand) => listening.save_by_hand(),
            Ok(Cmd::Listen(None)) => {
                live.channel(&mic).set_tap(None);
                return;
            }
            Ok(Cmd::Listen(Some((next_mic, next_commands)))) => {
                live.channel(&mic).set_tap(None);
                mic = next_mic;
                commands = next_commands;
                match build_listener(&model, &live, collect.clone(), mic.clone(), commands.clone()) {
                    Ok(next) => { listening = next; *problem.lock().unwrap() = None; }
                    Err(error) => {
                        *problem.lock().unwrap() = Some(error);
                        return;
                    }
                }
            }
            Err(TryRecvError::Empty) => {
                if listening.step() {
                    let _ = heard.send(quick.save());
                    ctx.request_repaint();
                }
            }
            Err(TryRecvError::Disconnected) => {
                live.channel(&mic).set_tap(None);
                return;
            }
        }
    }
}

fn build_listener<'a>(model: &'a Model, live: &LiveAudio, collect: Arc<AtomicBool>, mic: String, commands: Vec<String>) -> Result<Listening<'a>, String> {
    let mut warnings = Vec::new();
    let grammar = commands_with_unknown(&commands);
    model.grammar_graph(&grammar, Some(UNKNOWN_COST), utter::recognizer::DEFAULT_MAX_GRAPH_STATES, |warning| warnings.push(warning))
        .map_err(|error| format!("Voice command list isn't supported by the offline model: {error}"))?;
    if !warnings.is_empty() {
        return Err("Some command words are not in the offline English model. Use common English words.".into());
    }
    let options = utter::recognizer::RecognizerOptions {
        unknown_cost: Some(UNKNOWN_COST),
        ..Default::default()
    };
    let recognizer = Recognizer::with_options(model, MODEL_RATE as f32, &grammar, &options)
        .map_err(|error| format!("Voice command list isn't supported by the offline model: {error}"))?;
    let (sound_tx, sound_rx) = channel();
    live.channel(&mic).set_tap(Some(sound_tx));
    Ok(Listening {
        commands: commands.iter().map(|c| normalized(c)).collect(),
        recognizer,
        sound: sound_rx,
        collect,
        recent: VecDeque::new(),
        resample_tail: Vec::new(),
        snippet_at: f64::NEG_INFINITY,
        clock: 0.0,
    })
}

fn model_dir() -> Result<PathBuf, String> {
    let base = dirs::data_local_dir().or_else(dirs::data_dir).ok_or("couldn't find the local application data folder")?;
    Ok(base.join("CLIPIT").join("voice").join(MODEL_NAME))
}

fn load_model() -> Result<Model, String> {
    let path = model_dir()?;
    if !path.join("am/final.mdl").is_file() {
        download_model(&path)?;
    }
    Model::open(&path).map_err(|e| format!("couldn't load the offline speech model: {e}"))
}

fn download_model(path: &Path) -> Result<(), String> {
    let parent = path.parent().ok_or("model path has no parent folder")?;
    std::fs::create_dir_all(parent).map_err(|e| format!("couldn't create voice model folder: {e}"))?;
    let zip_path = parent.join("vosk-model.zip.part");
    let stage = parent.join("vosk-model.unpacking");
    let mut response = ureq::get(MODEL_URL).call().map_err(|e| format!("couldn't download the offline voice model: {e}"))?;
    let mut reader = response.body_mut().with_config().limit(128 * 1024 * 1024).reader();
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes).map_err(|e| format!("voice model download failed: {e}"))?;
    let digest = Sha256::digest(&bytes);
    let actual = digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    if actual != MODEL_SHA256 {
        return Err("voice model download failed its SHA-256 check".into());
    }
    std::fs::write(&zip_path, &bytes).map_err(|e| format!("couldn't save voice model: {e}"))?;
    std::fs::create_dir_all(&stage).map_err(|e| format!("couldn't prepare voice model extraction: {e}"))?;
    let mut archive = zip::ZipArchive::new(std::fs::File::open(&zip_path).map_err(|e| e.to_string())?).map_err(|e| format!("voice model archive is invalid: {e}"))?;
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).map_err(|e| format!("voice model archive is invalid: {e}"))?;
        let Some(relative) = file.enclosed_name() else { continue };
        let Some(relative) = relative.strip_prefix(MODEL_NAME).ok() else { continue };
        if relative.as_os_str().is_empty() { continue; }
        let target = stage.join(relative);
        if file.is_dir() {
            std::fs::create_dir_all(&target).map_err(|e| e.to_string())?;
        } else {
            if let Some(folder) = target.parent() { std::fs::create_dir_all(folder).map_err(|e| e.to_string())?; }
            let mut out = std::fs::File::create(&target).map_err(|e| e.to_string())?;
            std::io::copy(&mut file, &mut out).map_err(|e| e.to_string())?;
        }
    }
    if !stage.join("am/final.mdl").is_file() {
        return Err("downloaded voice model is missing its acoustic model".into());
    }
    if path.exists() { std::fs::remove_dir_all(path).map_err(|e| e.to_string())?; }
    std::fs::rename(&stage, path).map_err(|e| format!("couldn't install voice model: {e}"))?;
    let _ = std::fs::remove_file(zip_path);
    Ok(())
}

struct Listening<'a> {
    commands: Vec<String>,
    recognizer: Recognizer<'a>,
    sound: Receiver<Vec<f32>>,
    collect: Arc<AtomicBool>,
    recent: VecDeque<f32>,
    resample_tail: Vec<f32>,
    snippet_at: f64,
    clock: f64,
}

impl Listening<'_> {
    fn save_by_hand(&mut self) {
        if !self.collect.load(Ordering::Relaxed) || self.clock - self.snippet_at < 2.0 {
            return;
        }
        self.snippet_at = self.clock;
        let count = (voice_samples::BY_HAND * MODEL_RATE as f64) as usize;
        let audio: Vec<f32> = self.recent.iter().skip(self.recent.len().saturating_sub(count)).copied().collect();
        voice_samples::save_new(Kind::ByHand, 0.0, None, &audio);
    }

    fn step(&mut self) -> bool {
        let Ok(block) = self.sound.recv_timeout(Duration::from_millis(100)) else { return false };
        let mut all = block;
        all.extend(self.sound.try_iter().flatten());
        self.clock += all.len() as f64 / RATE as f64;
        let input = if RATE == MODEL_RATE { all } else { self.downsample(&all) };
        if self.collect.load(Ordering::Relaxed) {
            self.recent.extend(input.iter().copied());
            let keep = ((voice_samples::BY_HAND + 1.0) * MODEL_RATE as f64) as usize;
            while self.recent.len() > keep { self.recent.pop_front(); }
        } else {
            self.recent.clear();
        }
        let Ok(step) = self.recognizer.accept_f32(&input) else { return false };
        if !step.endpoint { return false; }
        let Some(transcript) = recognized_text(self.recognizer.result()) else { return false };
        if !is_configured_command(&transcript, &self.commands) || self.clock - self.snippet_at < 1.0 {
            return false;
        }
        eprintln!("voice: recognized configured clip command");
        self.snippet_at = self.clock;
        if self.collect.load(Ordering::Relaxed) {
            let audio: Vec<f32> = self.recent.iter().copied().collect();
            voice_samples::save_new(Kind::Fired, 1.0, Some(voice_samples::BEFORE as f32), &audio);
        }
        true
    }

    fn downsample(&mut self, samples: &[f32]) -> Vec<f32> {
        let mut all = std::mem::take(&mut self.resample_tail);
        all.extend_from_slice(samples);
        let usable = all.len().saturating_sub(4);
        let mut output = Vec::with_capacity(samples.len() / 3 + 2);
        let mut index = 0;
        while index < usable {
            let window = &all[index..index + 5];
            output.push(window[0] * 0.05 + window[1] * 0.25 + window[2] * 0.4 + window[3] * 0.25 + window[4] * 0.05);
            index += 3;
        }
        self.resample_tail = all[index..].to_vec();
        output
    }
}

#[cfg(test)]
mod tests {
    use super::{MAX_COMMAND_WORDS, commands_with_unknown, is_configured_command, normalized, parse_commands, recognized_text};

    #[test]
    fn parses_multiple_commands_and_ignores_duplicates() {
        assert_eq!(parse_commands("Jarvis clip that\n\nClip this\njarvis  clip that"), ["jarvis clip that", "clip this"]);
    }

    #[test]
    fn normalizes_transcripts_for_exact_command_matching() {
        assert_eq!(normalized("Jarvis, clip that!"), "jarvis clip that");
        let commands = parse_commands("Jarvis clip that\nClip this");
        assert!(is_configured_command("Jarvis, clip that!", &commands));
        assert!(!is_configured_command("could you clip this part", &commands));
        assert!(!is_configured_command("[unk]", &commands));
    }

    #[test]
    fn rejects_commands_embedded_in_conversation_or_unknown_speech() {
        let commands = parse_commands("clip that\njarvis clip this");
        for transcript in [
            "could you clip that part please",
            "[unk] clip that",
            "[unk] [unk] clip that",
            "clip that [unk]",
            "jarvis [unk] clip this",
        ] {
            assert!(!is_configured_command(transcript, &commands), "accepted {transcript:?}");
        }
        assert!(is_configured_command("Clip that!", &commands));
        assert!(is_configured_command("Jarvis, clip this!", &commands));
    }

    #[test]
    fn only_reads_a_text_transcript_from_a_valid_result() {
        assert_eq!(recognized_text(r#"{"text":"Jarvis, clip that!"}"#).as_deref(), Some("Jarvis, clip that!"));
        assert_eq!(recognized_text(r#"{"text":7}"#), None);
        assert_eq!(recognized_text("not json"), None);
    }

    #[test]
    fn grammar_has_an_out_of_list_path() {
        let commands = parse_commands("Jarvis clip that\nClip this");
        let grammar = commands_with_unknown(&commands);
        assert_eq!(grammar.get(commands.len()).map(String::as_str), Some("[unk]"));
        assert_eq!(grammar.last().map(String::as_str), Some("[unk] [unk] [unk] [unk] [unk] [unk] [unk] [unk] [unk] [unk] [unk] [unk]"));
        assert_eq!(grammar.len(), commands.len() + MAX_COMMAND_WORDS);
    }
}
