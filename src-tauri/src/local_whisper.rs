use anyhow::{bail, Context, Result};
use std::path::Path;
use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};

fn cpu_thread_count(available: usize) -> i32 {
    available.saturating_sub(1).clamp(1, 8) as i32
}

pub fn validate_audio(samples: &[f32]) -> Result<()> {
    if samples.is_empty() {
        bail!("Запись пустая. Попробуйте записать голос ещё раз.");
    }

    Ok(())
}

pub fn transcribe_samples(model_path: &Path, samples: &[f32]) -> Result<String> {
    validate_audio(samples)?;

    if !model_path.is_file() {
        bail!("Локальная модель не установлена. Скачайте её в настройках.");
    }

    let context = WhisperContext::new_with_params(model_path, WhisperContextParameters::default())
        .context("Не удалось загрузить локальную модель Whisper")?;
    let mut state = context
        .create_state()
        .context("Не удалось подготовить локальное распознавание")?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    let available_threads = std::thread::available_parallelism()
        .map(std::num::NonZeroUsize::get)
        .unwrap_or(1);
    params.set_n_threads(cpu_thread_count(available_threads));
    params.set_print_special(false);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_timestamps(false);
    params.set_no_timestamps(true);
    params.set_suppress_blank(true);
    params.set_language(None);

    state
        .full(params, samples)
        .context("Не удалось распознать запись локально")?;

    let mut transcript = String::new();
    for segment in state.as_iter() {
        transcript.push_str(
            segment
                .to_str()
                .context("Не удалось прочитать результат локального распознавания")?,
        );
    }

    let transcript = transcript.trim().to_owned();
    if transcript.is_empty() {
        bail!("Не удалось распознать речь: результат пустой.");
    }

    Ok(transcript)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_missing_model_before_loading_whisper() {
        let error = transcribe_samples(
            std::path::Path::new("/missing/ggml-small.bin"),
            &[0.0; 1600],
        )
        .unwrap_err();
        assert!(error.to_string().contains("не установлена"));
    }

    #[test]
    fn rejects_empty_audio() {
        let error = validate_audio(&[]).unwrap_err();
        assert!(error.to_string().contains("пустая"));
    }

    #[test]
    fn cpu_thread_count_keeps_one_core_free_and_caps_heavy_work() {
        assert_eq!(cpu_thread_count(1), 1);
        assert_eq!(cpu_thread_count(4), 3);
        assert_eq!(cpu_thread_count(32), 8);
    }

    #[test]
    fn portable_cpu_build_keeps_the_fast_greedy_decoder() {
        let source = include_str!("local_whisper.rs");
        let greedy_constructor = ["SamplingStrategy", "Greedy { best_of: 1 }"].join("::");
        let beam_search_constructor = ["SamplingStrategy", "BeamSearch"].join("::");

        assert!(source.contains(&greedy_constructor));
        assert!(!source.contains(&beam_search_constructor));
    }
}
