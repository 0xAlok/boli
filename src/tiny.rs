use boli::speech::{Model, SAMPLE_RATE};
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
        || spec.sample_rate != SAMPLE_RATE
        || spec.bits_per_sample != 16
        || spec.sample_format != hound::SampleFormat::Int
    {
        return Err("TinyASR requires a 16 kHz mono PCM16 WAV".into());
    }
    let model = env::var_os("BOLI_TINYASR_MODEL").ok_or("TinyASR model path is missing")?;
    let vad = env::var_os("BOLI_TINYASR_VAD").ok_or("TinyASR VAD path is missing")?;
    let models = Model::load(model, vad)?;
    let mut recognizer = models.session(language)?;
    let mut samples = audio.samples::<i16>();
    let mut chunk = Vec::with_capacity(SAMPLE_RATE as usize);
    loop {
        chunk.clear();
        for sample in samples.by_ref().take(SAMPLE_RATE as usize) {
            let sample = sample.map_err(|error| format!("cannot read WAV samples: {error}"))?;
            chunk.push(sample);
        }
        if chunk.is_empty() {
            break;
        }
        recognizer.push_pcm16(&chunk);
    }
    recognizer.finish()
}
