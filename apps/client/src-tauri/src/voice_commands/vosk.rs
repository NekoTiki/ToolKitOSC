use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::path::Path;
use std::rc::Rc;

use libloading::Library;
use serde::Deserialize;

use super::phrases::{Token, UNKNOWN};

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
        CString::new(word).is_ok_and(|word| unsafe { (self.0.api.find_word)(self.0.pointer, word.as_ptr()) } >= 0)
    }

    pub fn recognizer(&self, rate: f32, mut grammar: Vec<String>) -> Result<Recognizer, String> {
        grammar.push(UNKNOWN.into());
        let grammar = serde_json::to_string(&grammar).map_err(|err| err.to_string())?;
        let grammar = CString::new(grammar).map_err(|err| err.to_string())?;
        let pointer = unsafe { (self.0.api.new_with_grammar)(self.0.pointer, rate, grammar.as_ptr()) };
        if pointer.is_null() {
            return Err("The speech engine refused the commands".into());
        }
        unsafe { (self.0.api.set_words)(pointer, 1) };
        Ok(Recognizer { model: self.0.clone(), pointer })
    }
}

pub struct Recognizer {
    model: Rc<Loaded>,
    pointer: Pointer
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

    fn words(said: Said) -> Vec<Token> {
        said.result.into_iter().map(|word| Token { word: word.word, confidence: word.conf }).collect()
    }

    pub fn feed(&mut self, samples: &[i16]) -> Option<Vec<Token>> {
        let done = unsafe { (self.model.api.accept)(self.pointer, samples.as_ptr(), samples.len() as c_int) };
        (done > 0).then(|| Self::words(self.read(self.model.api.result)))
    }

    pub fn so_far(&mut self) -> String {
        self.read(self.model.api.partial).partial
    }

    pub fn finish(&mut self) -> Vec<Token> {
        Self::words(self.read(self.model.api.last))
    }
}
