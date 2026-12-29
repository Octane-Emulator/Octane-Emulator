//! Having a line of chat translated.
//!
//! Google is asked, by its page for everybody, which needs no key. That takes as long as it does, so two threads of its
//! own do it for the whole hotel, and no more than so many lines wait for them. What has been translated is
//! remembered for some hours.

pub mod packet;

use std::collections::HashMap;
use std::io::Read as _;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use serde_json::Value;
use thiserror::Error;

use crate::house::Settings;

const ADDRESS: &str = "https://translate.googleapis.com/translate_a/single";
/// How long a text may be.
const LONGEST: usize = 500;
/// How many threads ask.
const THREADS: usize = 2;
/// How many texts wait for them.
const WAITING: usize = 32;
const REMEMBERED: Duration = Duration::from_secs(6 * 60 * 60);
const MOST_REMEMBERED: usize = 2048;
/// How much is read of what Google says when it does not want to.
const LONGEST_REFUSAL: u64 = 64 * 1024;

/// The languages there are, by how Google knows them and what they are called.
pub(crate) const LANGUAGES: [(&str, &str); 109] = [
    ("af", "Afrikaans"),
    ("sq", "Albanian"),
    ("am", "Amharic"),
    ("ar", "Arabic"),
    ("hy", "Armenian"),
    ("az", "Azerbaijani"),
    ("eu", "Basque"),
    ("be", "Belarusian"),
    ("bn", "Bengali"),
    ("bs", "Bosnian"),
    ("bg", "Bulgarian"),
    ("ca", "Catalan"),
    ("ceb", "Cebuano"),
    ("ny", "Chichewa"),
    ("zh-CN", "Chinese (Simplified)"),
    ("zh-TW", "Chinese (Traditional)"),
    ("co", "Corsican"),
    ("hr", "Croatian"),
    ("cs", "Czech"),
    ("da", "Danish"),
    ("nl", "Dutch"),
    ("en", "English"),
    ("eo", "Esperanto"),
    ("et", "Estonian"),
    ("tl", "Filipino"),
    ("fi", "Finnish"),
    ("fr", "French"),
    ("fy", "Frisian"),
    ("gl", "Galician"),
    ("ka", "Georgian"),
    ("de", "German"),
    ("el", "Greek"),
    ("gu", "Gujarati"),
    ("ht", "Haitian Creole"),
    ("ha", "Hausa"),
    ("haw", "Hawaiian"),
    ("iw", "Hebrew"),
    ("hi", "Hindi"),
    ("hmn", "Hmong"),
    ("hu", "Hungarian"),
    ("is", "Icelandic"),
    ("ig", "Igbo"),
    ("id", "Indonesian"),
    ("ga", "Irish"),
    ("it", "Italian"),
    ("ja", "Japanese"),
    ("jw", "Javanese"),
    ("kn", "Kannada"),
    ("kk", "Kazakh"),
    ("km", "Khmer"),
    ("rw", "Kinyarwanda"),
    ("ko", "Korean"),
    ("ku", "Kurdish"),
    ("ky", "Kyrgyz"),
    ("lo", "Lao"),
    ("la", "Latin"),
    ("lv", "Latvian"),
    ("lt", "Lithuanian"),
    ("lb", "Luxembourgish"),
    ("mk", "Macedonian"),
    ("mg", "Malagasy"),
    ("ms", "Malay"),
    ("ml", "Malayalam"),
    ("mt", "Maltese"),
    ("mi", "Maori"),
    ("mr", "Marathi"),
    ("mn", "Mongolian"),
    ("my", "Myanmar"),
    ("ne", "Nepali"),
    ("no", "Norwegian"),
    ("or", "Odia"),
    ("ps", "Pashto"),
    ("fa", "Persian"),
    ("pl", "Polish"),
    ("pt", "Portuguese"),
    ("pa", "Punjabi"),
    ("ro", "Romanian"),
    ("ru", "Russian"),
    ("sm", "Samoan"),
    ("gd", "Scots"),
    ("sr", "Serbian"),
    ("st", "Sesotho"),
    ("sn", "Shona"),
    ("sd", "Sindhi"),
    ("si", "Sinhala"),
    ("sk", "Slovak"),
    ("sl", "Slovenian"),
    ("so", "Somali"),
    ("es", "Spanish"),
    ("su", "Sundanese"),
    ("sw", "Swahili"),
    ("sv", "Swedish"),
    ("tg", "Tajik"),
    ("ta", "Tamil"),
    ("tt", "Tatar"),
    ("te", "Telugu"),
    ("th", "Thai"),
    ("tr", "Turkish"),
    ("tk", "Turkmen"),
    ("uk", "Ukrainian"),
    ("ur", "Urdu"),
    ("ug", "Uyghur"),
    ("uz", "Uzbek"),
    ("vi", "Vietnamese"),
    ("cy", "Welsh"),
    ("xh", "Xhosa"),
    ("yi", "Yiddish"),
    ("yo", "Yoruba"),
    ("zu", "Zulu"),
];

/// What is settled about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranslationCare {
    /// Whether it is done at all.
    pub is_on: bool,
    /// How long is waited for an answer.
    pub patience: Duration,
    /// Where it is asked. No setting changes it.
    pub address: String,
}

impl Default for TranslationCare {
    fn default() -> Self {
        Self {
            is_on: true,
            patience: Duration::from_secs(5),
            address: ADDRESS.to_owned(),
        }
    }
}

impl TranslationCare {
    pub(crate) fn read(settings: &Settings) -> Self {
        let patience: u64 = settings.number("translate.google.timeout.ms", 5000);
        Self {
            is_on: settings.flag("translate.google.enabled", true),
            patience: Duration::from_millis(patience.max(1000)),
            ..Self::default()
        }
    }
}

/// A text that has been translated, or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    /// Why not, or nothing.
    pub refusal: String,
    /// The text.
    pub text: String,
    /// The same in another language, or in its own if it is not translated.
    pub translated: String,
    /// The language it is in, as far as Google can tell.
    pub from: String,
    /// The language it was to be translated into.
    pub to: String,
}

/// Why Google has said nothing of use.
#[derive(Debug, Error)]
enum Mute {
    #[error("Google cannot be asked: {0}")]
    Unreachable(#[from] ureq::Error),
    #[error("what Google says cannot be read: {0}")]
    Broken(#[from] std::io::Error),
    #[error("what Google says is not what it should be")]
    Odd,
}

/// What Google says to a text.
enum Said {
    Translated { text: String, from: String },
    Refused(String),
}

type Remembered = HashMap<(String, String), (Instant, Translation)>;

/// What the threads share.
#[derive(Debug)]
struct Interpreter {
    care: TranslationCare,
    remembered: Mutex<Remembered>,
}

struct Job {
    text: String,
    to: String,
    reply: Box<dyn FnOnce(Translation) + Send>,
}

/// Has texts translated.
#[derive(Debug)]
pub struct Translator {
    interpreter: Arc<Interpreter>,
    /// Those who ask start with the first text.
    queue: Option<SyncSender<Job>>,
}

impl Translation {
    fn refused(text: String, to: String, why: &str) -> Self {
        Self {
            refusal: why.to_owned(),
            translated: text.clone(),
            text,
            from: String::new(),
            to,
        }
    }

    /// Whether it has been.
    #[must_use]
    pub const fn is_done(&self) -> bool {
        self.refusal.is_empty()
    }
}

impl Translator {
    /// One that goes by these.
    #[must_use]
    pub fn new(care: TranslationCare) -> Self {
        Self {
            interpreter: Arc::new(Interpreter {
                care,
                remembered: Mutex::default(),
            }),
            queue: None,
        }
    }

    /// Has a text translated. `reply` gets it, on another thread if somebody has to be asked.
    pub fn translate(
        &mut self,
        text: String,
        to: &str,
        reply: impl FnOnce(Translation) + Send + 'static,
    ) {
        let to = language(to);
        if !self.interpreter.care.is_on {
            return reply(Translation::refused(text, to, "Translation is disabled."));
        }
        if text.encode_utf16().count() > LONGEST {
            let why = "Text is too long to translate.";
            return reply(Translation::refused(text, to, why));
        }
        let reply = Box::new(reply);
        let queue = self.queue.get_or_insert_with(|| hire(&self.interpreter));
        let job = Job { text, to, reply };
        if let Err(TrySendError::Full(job) | TrySendError::Disconnected(job)) = queue.try_send(job)
        {
            let why = "Translation is busy, try again shortly.";
            (job.reply)(Translation::refused(job.text, job.to, why));
        }
    }
}

/// Sets the threads to work, for as long as there is somebody who has something for them.
fn hire(interpreter: &Arc<Interpreter>) -> SyncSender<Job> {
    let (queue, jobs) = sync_channel(WAITING);
    let jobs: Arc<Mutex<Receiver<Job>>> = Arc::new(Mutex::new(jobs));
    for number in 0..THREADS {
        let (interpreter, jobs) = (Arc::clone(interpreter), Arc::clone(&jobs));
        let thread = std::thread::Builder::new().name(format!("translations-{number}"));
        let hired = thread.spawn(move || {
            loop {
                let next = jobs.lock().unwrap_or_else(PoisonError::into_inner).recv();
                let Ok(Job { text, to, reply }) = next else {
                    return;
                };
                reply(interpreter.translate(text, to));
            }
        });
        if let Err(error) = hired {
            tracing::error!(%error, "nobody can ask for translations");
        }
    }
    queue
}

impl Interpreter {
    fn translate(&self, text: String, to: String) -> Translation {
        // What has nothing in it is the same in every language.
        if text.trim_matches(|sign| sign <= ' ').is_empty() {
            return Translation {
                refusal: String::new(),
                translated: text.clone(),
                text,
                from: String::new(),
                to,
            };
        }
        let about = (to, text);
        if let Some(translation) = self.recall(&about) {
            return translation;
        }
        let said = self.ask(&about.1, &about.0);
        let (to, text) = about.clone();
        match said {
            Ok(Said::Translated {
                text: translated,
                from,
            }) => {
                let translated = if translated.is_empty() {
                    text.clone()
                } else {
                    translated
                };
                let translation = Translation {
                    refusal: String::new(),
                    text,
                    translated,
                    from,
                    to,
                };
                self.remember(about, translation.clone());
                translation
            }
            Ok(Said::Refused(why)) => Translation::refused(text, to, &why),
            Err(error) => {
                tracing::error!(%error, "a text is not translated");
                let why = "Failed to translate text with Google Translate.";
                Translation::refused(text, to, why)
            }
        }
    }

    fn recall(&self, about: &(String, String)) -> Option<Translation> {
        let remembered = self.remembered.lock();
        let remembered = remembered.unwrap_or_else(PoisonError::into_inner);
        let (since, translation) = remembered.get(about)?;
        (since.elapsed() <= REMEMBERED).then(|| translation.clone())
    }

    fn remember(&self, about: (String, String), translation: Translation) {
        let remembered = self.remembered.lock();
        let mut remembered = remembered.unwrap_or_else(PoisonError::into_inner);
        if remembered.len() >= MOST_REMEMBERED {
            let oldest = remembered.iter().min_by_key(|(_, (since, _))| *since);
            if let Some(oldest) = oldest.map(|(about, _)| about.clone()) {
                remembered.remove(&oldest);
            }
        }
        remembered.insert(about, (Instant::now(), translation));
    }

    fn ask(&self, text: &str, to: &str) -> Result<Said, Mute> {
        let patience = Some(self.care.patience);
        let agent: ureq::Agent = ureq::Agent::config_builder()
            .proxy(None)
            .http_status_as_error(false)
            .timeout_connect(patience)
            .timeout_recv_response(patience)
            .timeout_recv_body(patience)
            .build()
            .into();
        let address = format!(
            "{}?client=gtx&sl=auto&tl={}&dt=t&q={}",
            self.care.address,
            encoded(to),
            encoded(text)
        );
        let mut said = agent
            .get(address)
            .header("Accept", "application/json")
            .call()?;
        let number = said.status().as_u16();
        if number != 200 {
            let mut why = Vec::new();
            let reader = said.body_mut().as_reader();
            let is_read = reader.take(LONGEST_REFUSAL).read_to_end(&mut why).is_ok();
            let why = is_read
                .then(|| reason(&String::from_utf8_lossy(&why)))
                .flatten();
            let why = why
                .unwrap_or_else(|| format!("Google Translate request failed with HTTP {number}."));
            return Ok(Said::Refused(why));
        }
        let mut text = Vec::new();
        said.body_mut().as_reader().read_to_end(&mut text)?;
        let text = String::from_utf8_lossy(&text);
        let said: Value = serde_json::from_str(&text).map_err(|_| Mute::Odd)?;
        translated(&said).ok_or(Mute::Odd)
    }
}

/// Why Google does not want to, if it says so in the way it does.
fn reason(said: &str) -> Option<String> {
    let said: Value = serde_json::from_str(said).ok()?;
    let why = said.get("error")?.get("message")?;
    plain(why).filter(|_| !why.is_array())
}

/// What a value is as a text. A list of one thing is that thing.
fn plain(value: &Value) -> Option<String> {
    match value {
        Value::String(text) => Some(text.clone()),
        Value::Number(number) => Some(number.to_string()),
        Value::Bool(flag) => Some(flag.to_string()),
        Value::Array(list) => match list.as_slice() {
            [one] => plain(one),
            _ => None,
        },
        Value::Null | Value::Object(_) => None,
    }
}

/// What Google has made of a text, which it says in parts.
fn translated(said: &Value) -> Option<Said> {
    let said = said.as_array()?;
    let mut text = String::new();
    for part in said.first().and_then(Value::as_array).into_iter().flatten() {
        let first = part.as_array().and_then(|part| part.first());
        if let Some(first) = first.filter(|first| !first.is_null()) {
            text.push_str(&plain(first)?);
        }
    }
    let from = match said.get(2) {
        None | Some(Value::Null) => String::new(),
        Some(from) => plain(from)?,
    };
    Some(Said::Translated { text, from })
}

/// A language as Google knows it, from how a client writes it.
fn language(written: &str) -> String {
    let written = written.trim_matches(|sign| sign <= ' ');
    if written.is_empty() {
        return "en".to_owned();
    }
    let written = written.replace('_', "-");
    // Nothing comes after what is at the end.
    let mut parts = written.trim_end_matches('-').split('-');
    match (parts.next(), parts.next()) {
        (Some(language), Some(country)) => format!("{language}-{}", country.to_uppercase()),
        _ => written,
    }
}

/// A text as it is in an address.
fn encoded(text: &str) -> String {
    let mut encoded = String::new();
    for byte in text.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'-' | b'*' | b'_' => {
                encoded.push(char::from(byte));
            }
            b' ' => encoded.push('+'),
            _ => {
                encoded.push('%');
                for half in [byte >> 4, byte & 15] {
                    let digit = char::from_digit(half.into(), 16).unwrap_or('0');
                    encoded.push(digit.to_ascii_uppercase());
                }
            }
        }
    }
    encoded
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_language_is_known_however_it_is_written() {
        for (written, right) in [
            ("nl", "nl"),
            (" ", "en"),
            ("en_us", "en-US"),
            ("zh_cn_x", "zh-CN"),
            ("en-", "en-"),
            ("--", "--"),
        ] {
            assert_eq!(language(written), right, "{written}");
        }
    }
}
