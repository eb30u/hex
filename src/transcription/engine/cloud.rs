//! Cloud requests share the model owner's ordered job queue, but never need
//! to activate a local model. Background service requests stay local.

use super::*;
use crate::transcription::cloud::Profile;

impl TranscriptionEngine {
    /// User dictation may opt into a cloud profile; service-owned captures
    /// continue calling `finish`, which is always local.
    #[cfg(not(target_os = "macos"))]
    pub fn finish_dictation(
        &self,
        stream: Option<LiveStream>,
        pause_chunks: Option<PauseChunks>,
        clip: Vec<f32>,
    ) -> Result<PendingTranscript> {
        if crate::transcription::cloud::selected() {
            drop(stream);
            drop(pause_chunks);
            self.finish_cloud(clip)
        } else {
            self.finish(stream, pause_chunks, clip)
        }
    }

    pub fn finish_cloud(&self, clip: Vec<f32>) -> Result<PendingTranscript> {
        let profile = crate::transcription::cloud::profile();
        self.request(clip.len(), None, None, |job| Command::Cloud {
            profile,
            clip,
            job,
        })
    }
}

impl Worker {
    pub(super) fn run_cloud(
        &mut self,
        profile: Result<Option<Profile>, String>,
        clip: Vec<f32>,
        job: Job,
    ) {
        self.chunk_cache = None;
        self.dictating.store(true, Ordering::Release);
        self.stalled.store(false, Ordering::Release);
        self.running.enter(&job.cancel);
        job.start();
        let started = Instant::now();
        let result = profile
            .and_then(|profile| {
                let profile = profile.ok_or("No API speech model is selected")?;
                crate::transcription::cloud::transcribe(&profile, &clip, &job.cancel)
            })
            .map(|text| Transcribed {
                text,
                source: Source::Cloud,
                finish_ms: started.elapsed().as_millis() as u64,
            });
        job.finish(result);
        self.idle_since = Instant::now();
        self.dictating.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_dictations_keep_submission_order_without_opening_a_local_model() {
        let (engine, receiver) = TranscriptionEngine::for_test_without_streaming();
        let first = engine.finish_cloud(vec![0.1; 16]).unwrap();
        let second = engine.finish_cloud(vec![0.2; 32]).unwrap();
        for (size, text) in [(16, "first"), (32, "second")] {
            let Command::Cloud { clip, job, .. } = receiver.try_recv().unwrap() else {
                panic!("cloud dictation must not queue a local model load or local inference");
            };
            assert_eq!(clip.len(), size);
            job.start();
            job.finish(Ok(Transcribed {
                text: text.into(),
                source: Source::Cloud,
                finish_ms: 0,
            }));
        }
        assert_eq!(first.wait().unwrap().text, "first");
        assert_eq!(second.wait().unwrap().text, "second");
        assert_eq!(Source::Cloud.label(), "api");
    }
}
