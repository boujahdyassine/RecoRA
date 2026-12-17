//! Non-destructive clip timeline projection, time-remapping, and clip splitting.

use recora_core::ClipRegion;

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectedClip {
    pub clip_id: String,
    pub output_start_ms: f64,
    pub output_end_ms: f64,
    pub source_start_ms: f64,
    pub source_end_ms: f64,
    pub speed: f64,
}

#[derive(Debug, Clone, Default)]
pub struct TimelineProjection {
    pub segments: Vec<ProjectedClip>,
    pub total_output_duration_ms: f64,
}

impl TimelineProjection {
    pub fn from_clips(clips: &[ClipRegion], fallback_duration_ms: f64) -> Self {
        if clips.is_empty() {
            if fallback_duration_ms <= 0.0 {
                return Self::default();
            }
            return Self {
                segments: vec![ProjectedClip {
                    clip_id: "clip-1".to_string(),
                    output_start_ms: 0.0,
                    output_end_ms: fallback_duration_ms,
                    source_start_ms: 0.0,
                    source_end_ms: fallback_duration_ms,
                    speed: 1.0,
                }],
                total_output_duration_ms: fallback_duration_ms,
            };
        }

        let mut segments = Vec::with_capacity(clips.len());
        let mut cursor = 0.0_f64;
        for clip in clips {
            let out_dur = clip.output_duration_ms();
            if out_dur <= 0.0 {
                continue;
            }
            segments.push(ProjectedClip {
                clip_id: clip.id.clone(),
                output_start_ms: cursor,
                output_end_ms: cursor + out_dur,
                source_start_ms: clip.source_start(),
                source_end_ms: clip.source_end(),
                speed: clip.effective_speed(),
            });
            cursor += out_dur;
        }

        Self {
            segments,
            total_output_duration_ms: cursor,
        }
    }

    /// Maps an output playback time (ms) into the underlying video source timestamp (ms).
    pub fn output_to_source_ms(&self, output_ms: f64) -> Option<f64> {
        if self.segments.is_empty() {
            return None;
        }
        let clamped = output_ms.clamp(0.0, self.total_output_duration_ms);
        for seg in &self.segments {
            if clamped >= seg.output_start_ms && clamped <= seg.output_end_ms {
                let local_out = clamped - seg.output_start_ms;
                let source_ms = (seg.source_start_ms + local_out * seg.speed).min(seg.source_end_ms);
                return Some(source_ms);
            }
        }
        self.segments.last().map(|s| s.source_end_ms)
    }

    /// Maps a source video timestamp (ms) into the first matching output timeline position (ms).
    pub fn source_to_output_ms(&self, source_ms: f64) -> Option<f64> {
        for seg in &self.segments {
            if source_ms >= seg.source_start_ms && source_ms <= seg.source_end_ms {
                let local_src = source_ms - seg.source_start_ms;
                return Some(seg.output_start_ms + local_src / seg.speed);
            }
        }
        None
    }
}

/// Splits the clip containing `output_time_ms` into two contiguous clips, preserving source offsets and speed.
pub fn split_clip_at(clips: &[ClipRegion], output_time_ms: f64, next_id: String) -> Option<Vec<ClipRegion>> {
    const MIN_CLIP_MS: f64 = 100.0;
    let projection = TimelineProjection::from_clips(clips, 0.0);
    let mut result = Vec::with_capacity(clips.len() + 1);
    let mut did_split = false;

    for (idx, seg) in projection.segments.iter().enumerate() {
        let clip = &clips[idx];
        if !did_split
            && output_time_ms > seg.output_start_ms + MIN_CLIP_MS
            && output_time_ms < seg.output_end_ms - MIN_CLIP_MS
        {
            let local_out = output_time_ms - seg.output_start_ms;
            let split_src_delta = local_out * seg.speed;
            let split_timeline_pt = clip.start_ms + split_src_delta;
            let first_src_start = clip.source_start();

            result.push(ClipRegion {
                id: clip.id.clone(),
                start_ms: clip.start_ms,
                end_ms: split_timeline_pt,
                source_start_ms: Some(first_src_start),
                speed: clip.speed,
            });
            result.push(ClipRegion {
                id: next_id.clone(),
                start_ms: split_timeline_pt,
                end_ms: clip.end_ms,
                source_start_ms: Some(first_src_start + split_src_delta),
                speed: clip.speed,
            });
            did_split = true;
        } else {
            result.push(clip.clone());
        }
    }

    if did_split {
        Some(result)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projects_multi_speed_clips_and_splits_cleanly() {
        let clips = vec![
            ClipRegion {
                id: "c1".into(),
                start_ms: 0.0,
                end_ms: 4000.0,
                source_start_ms: Some(0.0),
                speed: 2.0, // 2000ms output
            },
            ClipRegion {
                id: "c2".into(),
                start_ms: 6000.0,
                end_ms: 10_000.0,
                source_start_ms: Some(6000.0),
                speed: 1.0, // 4000ms output
            },
        ];

        let proj = TimelineProjection::from_clips(&clips, 10_000.0);
        assert!((proj.total_output_duration_ms - 6000.0).abs() < 1e-6);
        assert!((proj.output_to_source_ms(1000.0).unwrap() - 2000.0).abs() < 1e-6);
        assert!((proj.output_to_source_ms(3000.0).unwrap() - 7000.0).abs() < 1e-6);

        let split = split_clip_at(&clips, 3000.0, "c3".into()).expect("split should succeed");
        assert_eq!(split.len(), 3);
        assert!((split[1].end_ms - 7000.0).abs() < 1e-6);
        assert!((split[2].source_start() - 7000.0).abs() < 1e-6);
    }
}
