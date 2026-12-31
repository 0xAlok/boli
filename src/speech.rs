//! Portable batch dictation. The host owns audio capture, storage, and text delivery.

use std::path::Path;

pub const SAMPLE_RATE: u32 = tinyasr::SAMPLE_RATE;
pub const DEFAULT_BEAM: usize = tinyasr::DEFAULT_BEAM;

pub struct Model(tinyasr::Models);

impl Model {
    pub fn load(model: impl AsRef<Path>, vad: impl AsRef<Path>) -> Result<Self, String> {
        tinyasr::Models::load_file(model, vad)
            .map(Self)
            .map_err(|error| format!("cannot load TinyASR models: {error}"))
    }

    pub fn from_bytes(model: &[u8], vad: &[u8]) -> Result<Self, String> {
        tinyasr::Models::load(tinyasr::Files { asr: model, vad })
            .map(Self)
            .map_err(|error| format!("cannot load TinyASR models: {error}"))
    }

    /// Language codes this pack can recognize, in the model's order.
    pub fn languages(&self) -> Vec<String> {
        self.0
            .langs()
            .iter()
            .map(|code| (*code).to_owned())
            .collect()
    }

    pub fn set_threads(&mut self, threads: usize) {
        self.0.set_threads(threads);
    }

    /// Starts a session for one explicit language; input is 16 kHz mono PCM16.
    pub fn session(&self, language: &str) -> Result<Session<'_>, String> {
        self.session_with_beam(language, DEFAULT_BEAM)
    }

    /// Beam width of one selects greedy decoding.
    pub fn session_with_beam(&self, language: &str, beam: usize) -> Result<Session<'_>, String> {
        if !(1..=DEFAULT_BEAM).contains(&beam) {
            return Err(format!(
                "TinyASR beam width must be between 1 and {DEFAULT_BEAM}"
            ));
        }
        let decoder = tinyasr::Transcription::new(&self.0, language, beam)?;
        Ok(Session {
            decoder,
            pcm: Vec::with_capacity(SAMPLE_RATE as usize),
            text: String::new(),
        })
    }
}

pub struct Session<'model> {
    decoder: tinyasr::Transcription<'model>,
    pcm: Vec<f32>,
    text: String,
}

impl Session<'_> {
    pub fn push_pcm16(&mut self, samples: &[i16]) {
        for chunk in samples.chunks(SAMPLE_RATE as usize) {
            self.pcm.clear();
            self.pcm
                .extend(chunk.iter().map(|&sample| f32::from(sample) / 32768.0));
            self.decoder.push(&self.pcm);
            append_words(&mut self.text, self.decoder.by_ref().flatten());
        }
    }

    pub fn finish(mut self) -> Result<String, String> {
        self.decoder.finish();
        append_words(&mut self.text, self.decoder.flatten());
        if self.text.trim().is_empty() {
            return Err("TinyASR returned no speech".into());
        }
        Ok(self.text)
    }
}

fn append_words(text: &mut String, words: impl IntoIterator<Item = tinyasr::Word>) {
    for word in words {
        if !text.is_empty() && !word.join {
            text.push(' ');
        }
        text.push_str(&word.text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_tokens_and_keeps_spacing_across_chunks() {
        let word = |text: &str, join| tinyasr::Word {
            text: text.into(),
            start: 0.0,
            end: 0.0,
            join,
        };
        let mut text = String::new();
        append_words(&mut text, [word("你", true), word("好", true)]);
        append_words(&mut text, [word("Boli", false)]);
        assert_eq!(text, "你好 Boli");
    }
}
