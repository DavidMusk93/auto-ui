//! Quantized softmax tree ensemble inference shared by all Auto-UI models.

use serde::{Deserialize, Serialize};
use serde_json::Value;

fn default_temperature() -> f64 {
    1.0
}

fn default_leaf_scale() -> i64 {
    32
}

#[derive(Debug, Clone, Deserialize)]
struct ModelArtifactRaw {
    labels: Vec<String>,
    #[serde(default, rename = "featureCount")]
    feature_count: Option<usize>,
    #[serde(default)]
    features: Vec<String>,
    #[serde(default = "default_leaf_scale", rename = "leafScale")]
    leaf_scale: i64,
    #[serde(default = "default_temperature")]
    temperature: f64,
    trees: Vec<Vec<Value>>,
}

#[derive(Debug, Clone)]
struct ModelArtifact {
    labels: Vec<String>,
    feature_count: usize,
    leaf_scale: i64,
    temperature: f64,
    trees: Vec<Vec<Value>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prediction {
    pub label: String,
    pub confidence: f32,
    pub probabilities: Vec<f32>,
}

impl Prediction {
    pub fn is(&self, label: &str) -> bool {
        self.label == label
    }
}

pub struct Classifier {
    artifact: ModelArtifact,
}

impl Classifier {
    pub(crate) fn from_json(json: &str) -> Result<Self, String> {
        let raw: ModelArtifactRaw =
            serde_json::from_str(json).map_err(|err| format!("invalid model JSON: {err}"))?;
        let feature_count = raw.feature_count.unwrap_or(raw.features.len());
        if raw.labels.is_empty() || raw.trees.len() != raw.labels.len() {
            return Err("model labels and tree classes disagree".to_string());
        }
        if feature_count == 0 {
            return Err("model feature count is missing".to_string());
        }
        Ok(Self {
            artifact: ModelArtifact {
                labels: raw.labels,
                feature_count,
                leaf_scale: raw.leaf_scale,
                temperature: raw.temperature,
                trees: raw.trees,
            },
        })
    }

    pub fn predict(&self, features: &[u8]) -> Prediction {
        if features.len() != self.artifact.feature_count {
            return Prediction {
                label: self.artifact.labels.first().cloned().unwrap_or_default(),
                confidence: 0.0,
                probabilities: vec![],
            };
        }
        let scale = self.artifact.leaf_scale.max(1) as f64;
        let logits: Vec<f64> = self
            .artifact
            .trees
            .iter()
            .map(|trees| {
                trees
                    .iter()
                    .map(|tree| apply_tree(tree, features) as f64)
                    .sum::<f64>()
            })
            .collect();
        let max = logits.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let temp = scale * self.artifact.temperature.max(0.01);
        let exps: Vec<f64> = logits.iter().map(|v| ((v - max) / temp).exp()).collect();
        let sum: f64 = exps.iter().sum();
        let probs: Vec<f32> = exps
            .iter()
            .map(|v| if sum > 0.0 { (v / sum) as f32 } else { 0.0 })
            .collect();
        let mut best = 0usize;
        for idx in 1..probs.len() {
            if probs[idx] > probs[best] {
                best = idx;
            }
        }
        Prediction {
            label: self.artifact.labels[best].clone(),
            confidence: probs.get(best).copied().unwrap_or(0.0),
            probabilities: probs,
        }
    }
}

fn apply_tree(tree: &Value, x: &[u8]) -> i64 {
    let mut current = tree;
    loop {
        let Some(nodes) = current.as_array() else {
            return 0;
        };
        if nodes.len() == 1 {
            return nodes[0].as_i64().unwrap_or(0);
        }
        if nodes.len() != 4 {
            return 0;
        }
        let feature = nodes[0].as_u64().unwrap_or(0) as usize;
        let threshold = nodes[1].as_i64().unwrap_or(0);
        let value = x.get(feature).copied().unwrap_or(0) as i64;
        current = if value <= threshold {
            &nodes[2]
        } else {
            &nodes[3]
        };
    }
}
