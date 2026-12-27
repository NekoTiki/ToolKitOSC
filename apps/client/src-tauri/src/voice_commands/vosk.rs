use std::collections::BTreeSet;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;
use std::rc::Rc;

use libloading::Library;
use serde::Deserialize;

use super::phrases::{Token, UNKNOWN};
use super::words::SOUNDS_LIKE;

type Pointer = *mut c_void;

struct Api {
    model_new: unsafe extern "C" fn(*const c_char) -> Pointer,
    model_free: unsafe extern "C" fn(Pointer),
    find_word: unsafe extern "C" fn(Pointer, *const c_char) -> c_int,
    new_with_grammar: unsafe extern "C" fn(Pointer, f32, *const c_char) -> Pointer,
    free: unsafe extern "C" fn(Pointer),
    set_words: unsafe extern "C" fn(Pointer, c_int),
    accept: unsafe extern "C" fn(Pointer, *const i16, c_int) -> c_int,
    result: unsafe extern "C" fn(Pointer) -> *const c_char,
    partial: unsafe extern "C" fn(Pointer) -> *const c_char,
    last: unsafe extern "C" fn(Pointer) -> *const c_char,
    _library: Library
}

#[cfg(windows)]
unsafe fn open(path: &Path) -> Result<Library, libloading::Error> {
    const LOAD_WITH_ALTERED_SEARCH_PATH: u32 = 8;
    libloading::os::windows::Library::load_with_flags(path, LOAD_WITH_ALTERED_SEARCH_PATH).map(Library::from)
}

#[cfg(not(windows))]
unsafe fn open(path: &Path) -> Result<Library, libloading::Error> {
    Library::new(path)
}

impl Api {
    fn load(path: &Path) -> Result<Self, libloading::Error> {
        unsafe {
            let library = open(path)?;
            let set_log_level = library.get::<unsafe extern "C" fn(c_int)>(b"vosk_set_log_level\0")?;
            set_log_level(-1);
            Ok(Self {
                model_new: *library.get(b"vosk_model_new\0")?,
                model_free: *library.get(b"vosk_model_free\0")?,
                find_word: *library.get(b"vosk_model_find_word\0")?,
                new_with_grammar: *library.get(b"vosk_recognizer_new_grm\0")?,
                free: *library.get(b"vosk_recognizer_free\0")?,
                set_words: *library.get(b"vosk_recognizer_set_words\0")?,
                accept: *library.get(b"vosk_recognizer_accept_waveform_s\0")?,
                result: *library.get(b"vosk_recognizer_result\0")?,
                partial: *library.get(b"vosk_recognizer_partial_result\0")?,
                last: *library.get(b"vosk_recognizer_final_result\0")?,
                _library: library
            })
        }
    }
}

struct Loaded {
    api: Api,
    pointer: Pointer
}

impl Drop for Loaded {
    fn drop(&mut self) {
        unsafe { (self.api.model_free)(self.pointer) }
    }
}

#[derive(Clone)]
pub struct Model(Rc<Loaded>);

impl Model {
    pub fn load(library: &Path, model: &Path) -> Result<Self, String> {
        let api = Api::load(library).map_err(|err| format!("Couldn't load the speech engine: {err}"))?;
        let path = CString::new(model.to_string_lossy().as_bytes()).map_err(|err| err.to_string())?;
        let pointer = unsafe { (api.model_new)(path.as_ptr()) };
        if pointer.is_null() {
            return Err("Couldn't load the language".into());
        }
        Ok(Self(Rc::new(Loaded { api, pointer })))
    }

    pub fn knows(&self, word: &str) -> bool {
        self.has(word) || self.stand_ins(word).next().is_some()
    }

    fn stand_ins(&self, word: &str) -> impl Iterator<Item = &'static str> + '_ {
        let all = SOUNDS_LIKE.iter().find(|(name, _)| *name == word && !self.has(name)).map_or(&[][..], |(_, all)| all);
        all.iter().copied().filter(|said| said.split(' ').all(|word| self.has(word)))
    }

    fn has(&self, word: &str) -> bool {
        CString::new(word).is_ok_and(|word| unsafe { (self.0.api.find_word)(self.0.pointer, word.as_ptr()) } >= 0)
    }

    pub fn recognizer(&self, rate: f32, grammar: Vec<String>) -> Result<Recognizer, String> {
        let (mut grammar, stand_ins) = swap(grammar, |word| self.stand_ins(word).collect());
        grammar.push(UNKNOWN.into());
        let grammar = serde_json::to_string(&grammar).map_err(|err| err.to_string())?;
        let grammar = CString::new(grammar).map_err(|err| err.to_string())?;
        let pointer = unsafe { (self.0.api.new_with_grammar)(self.0.pointer, rate, grammar.as_ptr()) };
        if pointer.is_null() {
            return Err("The speech engine refused the commands".into());
        }
        unsafe { (self.0.api.set_words)(pointer, 1) };
        Ok(Recognizer { model: self.0.clone(), pointer, stand_ins })
    }
}

pub struct Recognizer {
    model: Rc<Loaded>,
    pointer: Pointer,
    stand_ins: Vec<StandIn>
}

type StandIn = (&'static str, String);

fn swap(lines: Vec<String>, stand_ins: impl Fn(&str) -> Vec<&'static str>) -> (Vec<String>, Vec<StandIn>) {
    let words: BTreeSet<&str> = lines.iter().flat_map(|line| line.split(' ')).collect();
    let taken = |said: &str| lines.iter().any(|line| format!(" {line} ").contains(&format!(" {said} ")));
    let found: Vec<StandIn> = words.iter().flat_map(|word| stand_ins(word).into_iter().filter(|said| !taken(said)).map(|said| (said, (*word).to_owned()))).collect();
    let mut swapped = Vec::new();
    for line in &lines {
        let mut forms = vec![String::new()];
        for word in line.split(' ') {
            let mut said: Vec<&str> = found.iter().filter(|(_, name)| name == word).map(|(said, _)| *said).collect();
            if said.is_empty() {
                said.push(word);
            }
            forms = forms.iter().flat_map(|form| said.iter().map(move |said| format!("{form} {said}").trim().to_owned())).collect();
        }
        swapped.extend(forms);
    }
    (swapped, found)
}

fn restore(words: Vec<Token>, stand_ins: &[StandIn]) -> Vec<Token> {
    let mut restored = Vec::new();
    let mut rest = words.as_slice();
    while let Some(first) = rest.first() {
        let found = stand_ins.iter().find(|(said, _)| said.split(' ').count() <= rest.len() && said.split(' ').zip(rest).all(|(word, token)| word == token.word));
        let len = found.map_or(1, |(said, _)| said.split(' ').count());
        restored.push(found.map_or_else(|| first.clone(), |(_, name)| Token { word: name.clone(), confidence: rest[..len].iter().map(|token| token.confidence).fold(1.0, f32::min) }));
        rest = &rest[len..];
    }
    restored
}

impl Drop for Recognizer {
    fn drop(&mut self) {
        unsafe { (self.model.api.free)(self.pointer) }
    }
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Said {
    partial: String,
    result: Vec<SaidWord>
}

#[derive(Deserialize)]
struct SaidWord {
    word: String,
    conf: f32
}

impl Recognizer {
    fn read(&self, call: unsafe extern "C" fn(Pointer) -> *const c_char) -> Said {
        let text = unsafe {
            let text = call(self.pointer);
            if text.is_null() {
                return Said::default();
            }
            CStr::from_ptr(text).to_string_lossy()
        };
        serde_json::from_str(&text).unwrap_or_default()
    }

    fn words(&self, said: Said) -> Vec<Token> {
        restore(said.result.into_iter().map(|word| Token { word: word.word, confidence: word.conf }).collect(), &self.stand_ins)
    }

    pub fn feed(&mut self, samples: &[i16]) -> Option<Vec<Token>> {
        let done = unsafe { (self.model.api.accept)(self.pointer, samples.as_ptr(), samples.len() as c_int) };
        (done > 0).then(|| self.words(self.read(self.model.api.result)))
    }

    pub fn so_far(&mut self) -> String {
        let words = self.read(self.model.api.partial).partial.split_whitespace().map(|word| Token { word: word.to_owned(), confidence: 1.0 }).collect();
        restore(words, &self.stand_ins).into_iter().map(|token| token.word).collect::<Vec<_>>().join(" ")
    }

    pub fn finish(&mut self) -> Vec<Token> {
        self.words(self.read(self.model.api.last))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sounds(word: &str) -> Vec<&'static str> {
        SOUNDS_LIKE.iter().find(|(name, _)| *name == word).map_or(Vec::new(), |(_, all)| all.to_vec())
    }

    #[test]
    fn a_name_the_engine_doesnt_know_is_heard_through_words_that_sound_like_it() {
        let (lines, stand_ins) = swap(vec!["turn on domi".into(), "hush off".into()], sounds);
        assert_eq!(lines, ["turn on dough me", "turn on dummy", "turn on dom me", "hush off"]);
        let said = |text: &str| text.split(' ').zip([1.0, 0.9, 0.95, 0.85]).map(|(word, confidence)| Token { word: word.into(), confidence }).collect::<Vec<_>>();
        let heard = |text: &str| restore(said(text), &stand_ins).into_iter().map(|token| (token.word, token.confidence)).collect::<Vec<_>>();
        assert_eq!(heard("turn on dough me"), [("turn".to_owned(), 1.0), ("on".into(), 0.9), ("domi".into(), 0.85)]);
        assert_eq!(heard("dummy off"), [("domi".to_owned(), 1.0), ("off".into(), 0.9)]);
        assert_eq!(heard("dough off"), [("dough".to_owned(), 1.0), ("off".into(), 0.9)]);
    }

    #[test]
    fn another_controls_own_name_is_never_taken_for_a_toy() {
        let (lines, stand_ins) = swap(vec!["turn on domi".into(), "turn on dummy".into()], sounds);
        assert_eq!(lines, ["turn on dough me", "turn on dom me", "turn on dummy"]);
        assert!(stand_ins.iter().all(|(said, _)| *said != "dummy"));
    }
}
