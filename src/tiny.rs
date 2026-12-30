use std::{env, path::Path};

pub fn check(language: &str) -> Result<(), String> {
    if language == "auto" {
        return Err("TinyASR requires an explicit --language, such as en or hi".into());
    }
    for name in ["BOLI_TINYASR_MODEL", "BOLI_TINYASR_VAD"] {
        if !env::var_os(name).is_some_and(|path| Path::new(&path).is_file()) {
            return Err(format!("set {name} to an unpacked TinyASR model file"));
        }
    }
    Ok(())
}

pub fn transcribe(wav: &Path, language: &str) -> Result<String, String> {
    check(language)?;
    let mut audio =
        hound::WavReader::open(wav).map_err(|error| format!("cannot read WAV: {error}"))?;
    let spec = audio.spec();
    if spec.channels != 1
        || spec.sample_rate != tinyasr::SAMPLE_RATE
        || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int
    {
        return Err("TinyASR requires a 16 kHz mono PCM16 WAV".into());
    }
    let model = env::var_os("BOLI_TINYASR_MODEL").ok_or("TinyASR model path is missing")?;
    let vad = env::var_os("BOLI_TINYASR_VAD").ok_or("TinyASR VAD path is missing")?;
    let models = tinyasr::Models::load_file(model, vad)
        .map_err(|error| format!("cannot load TinyASR models: {error}"))?;
    let mut recognizer = tinyasr::Transcription::new(&models, language, tinyasr::DEFAULT_BEAM)?;
    let mut samples = audio.samples::<i16>();
    let mut chunk = Vec::with_capacity(tinyasr::SAMPLE_RATE as usize);
    let mut text = String::new();
    loop {
        chunk.clear();
        for sample in samples.by_ref().take(tinyasr::SAMPLE_RATE as usize) {
            let sample = sample.map_err(|error| format!("cannot read WAV samples: {error}"))?;
            chunk.push(f32::from(sample) / 32768.0);
        }
        if chunk.is_empty() {
            break;
        }
        recognizer.push(&chunk);
        for words in recognizer.by_ref() {
            append_words(&mut text, words);
        }
    }
    recognizer.finish();
    for words in recognizer {
        append_words(&mut text, words);
    }
    if text.trim().is_empty() {
        return Err("TinyASR returned no speech".into());
    }
    Ok(text)
}

fn append_words(text: &mut String, words: Vec<tinyasr::Word>) {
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
        append_words(&mut text, vec![word("你", true), word("好", true)]);
        append_words(&mut text, vec![word("Boli", false)]);
        assert_eq!(text, "你好 Boli");
    }
}
