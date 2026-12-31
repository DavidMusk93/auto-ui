//! Quantized softmax model inference shared by all Auto-UI models.
//!
//! Artifacts can be either legacy integer tree ensembles (`trees`) or
//! heuristic-ridge models (`weights` + optional explicit `rules`). Both paths
//! are pure integer/float deterministic scoring followed by softmax.

use serde::{Deserialize, Serialize};
use serde_json::Value;

fn default_temperature() -> f64 {
    1.0
}

fn default_leaf_scale() -> i64 {
    32
}

#[derive(Debug, Clone, Deserialize)]
struct ModelRuleCondRaw {
    f: usize,
    op: String,
    v: i64,
}

#[derive(Debug, Clone, Deserialize)]
struct ModelRuleRaw {
    #[serde(default, rename = "when")]
    conditions: Vec<ModelRuleCondRaw>,
    #[serde(default)]
    add: Vec<f64>,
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
    #[serde(default)]
    trees: Vec<Vec<Value>>,
    #[serde(default)]
    weights: Vec<Vec<f64>>,
    #[serde(default)]
    rules: Vec<ModelRuleRaw>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RuleOp {
    Ge,
    Gt,
    Le,
    Lt,
    Eq,
    Ne,
}

impl RuleOp {
    fn parse(raw: &str) -> Result<Self, String> {
        match raw {
            ">=" => Ok(Self::Ge),
            ">" => Ok(Self::Gt),
            "<=" => Ok(Self::Le),
            "<" => Ok(Self::Lt),
            "==" => Ok(Self::Eq),
            "!=" => Ok(Self::Ne),
            other => Err(format!("unsupported rule op '{other}'")),
        }
    }

    fn matches(self, value: i64, target: i64) -> bool {
        match self {
            Self::Ge => value >= target,
            Self::Gt => value > target,
            Self::Le => value <= target,
            Self::Lt => value < target,
            Self::Eq => value == target,
            Self::Ne => value != target,
        }
    }
}

#[derive(Debug, Clone)]
struct RuleCond {
    feature: usize,
    op: RuleOp,
    value: i64,
}

#[derive(Debug, Clone)]
struct ModelRule {
    conditions: Vec<RuleCond>,
    add: Vec<f64>,
}

#[derive(Debug, Clone)]
struct ModelArtifact {
    labels: Vec<String>,
    feature_count: usize,
    leaf_scale: i64,
    temperature: f64,
    trees: Vec<Vec<Value>>,
    weights: Vec<Vec<f64>>,
    rules: Vec<ModelRule>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Prediction {
    pub label: String,
    pub confidence: f32,
    pub probabilities: Vec<f32>,
    #[serde(default)]
    pub reason: String,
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
    pub fn from_json(json: &str) -> Result<Self, String> {
        let raw: ModelArtifactRaw =
            serde_json::from_str(json).map_err(|err| format!("invalid model JSON: {err}"))?;
        let feature_count = raw.feature_count.unwrap_or(raw.features.len());
        if raw.labels.is_empty() {
            return Err("model labels are empty".to_string());
        }
        if feature_count == 0 {
            return Err("model feature count is missing".to_string());
        }
        let class_count = raw.labels.len();
        if !raw.trees.is_empty() && raw.trees.len() != class_count {
            return Err("model labels and tree classes disagree".to_string());
        }
        if !raw.weights.is_empty() {
            if raw.weights.len() != class_count {
                return Err("model labels and linear classes disagree".to_string());
            }
            if raw.weights.iter().any(|row| row.len() != feature_count + 1) {
                return Err(format!(
                    "linear weights must have {} entries per class",
                    feature_count + 1
                ));
            }
        }
        if raw.trees.is_empty() && raw.weights.is_empty() {
            return Err("model has neither trees nor linear weights".to_string());
        }
        let mut rules = Vec::with_capacity(raw.rules.len());
        for rule in raw.rules {
            if rule.add.len() != class_count {
                return Err("rule add vector must match model labels".to_string());
            }
            let mut conditions = Vec::with_capacity(rule.conditions.len());
            for cond in rule.conditions {
                if cond.f >= feature_count {
                    return Err("rule condition feature index out of range".to_string());
                }
                conditions.push(RuleCond {
                    feature: cond.f,
                    op: RuleOp::parse(&cond.op)?,
                    value: cond.v,
                });
            }
            rules.push(ModelRule {
                conditions,
                add: rule.add,
            });
        }
        Ok(Self {
            artifact: ModelArtifact {
                labels: raw.labels,
                feature_count,
                leaf_scale: raw.leaf_scale,
                temperature: raw.temperature,
                trees: raw.trees,
                weights: raw.weights,
                rules,
            },
        })
    }

    pub fn predict(&self, features: &[u8]) -> Prediction {
        if features.len() != self.artifact.feature_count {
            return Prediction {
                label: self.artifact.labels.first().cloned().unwrap_or_default(),
                confidence: 0.0,
                probabilities: vec![],
                reason: "feature_count_mismatch".to_string(),
            };
        }
        let class_count = self.artifact.labels.len();
        let mut logits = vec![0.0f64; class_count];
        if !self.artifact.trees.is_empty() {
            for (class_idx, trees) in self.artifact.trees.iter().enumerate() {
                logits[class_idx] = trees
                    .iter()
                    .map(|tree| apply_tree(tree, features) as f64)
                    .sum();
            }
        }
        if !self.artifact.weights.is_empty() {
            let feature_count = self.artifact.feature_count;
            for (class_idx, weights) in self.artifact.weights.iter().enumerate() {
                let mut score = 0.0f64;
                for (feature_idx, value) in features.iter().enumerate() {
                    score += *value as f64 * weights[feature_idx];
                }
                score += weights[feature_count];
                logits[class_idx] += score;
            }
        }
        for rule in &self.artifact.rules {
            let matched = rule.conditions.iter().all(|cond| {
                let value = features.get(cond.feature).copied().unwrap_or(0) as i64;
                cond.op.matches(value, cond.value)
            });
            if matched {
                for (class_idx, delta) in rule.add.iter().enumerate() {
                    logits[class_idx] += *delta;
                }
            }
        }
        let max = logits.iter().cloned().fold(f64::NEG_INFINITY, f64::max);
        let temp = (self.artifact.leaf_scale.max(1) as f64) * self.artifact.temperature.max(0.01);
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
            reason: format!("model:{}", self.artifact.labels[best]),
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
