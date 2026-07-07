//! Token → cost estimation. Per-1M-token pricing for known models.
//!
//! Pricing data is approximate (as of 2026-07) and bundled into the
//! binary for offline lookup. When the user picks a model we don't
//! know about, we fall back to "$0.00" and surface a warning so the
//! user knows to check the provider's actual pricing.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct ModelPricing {
    pub input_per_million: f64,
    pub output_per_million: f64,
}

/// Pricing table. Keys are lowercased model names. `gpt-5.4-mini` matches
/// `gpt-5.4-mini`, `GPT-5.4-Mini`, etc.
pub fn pricing_for(model: &str) -> ModelPricing {
    let key = model.to_ascii_lowercase();
    if let Some(p) = PRICING.iter().find(|(k, _)| *k == key) {
        return p.1;
    }
    // Substring match: `claude-opus-4-8-20260101` should still resolve.
    for (k, p) in PRICING {
        if key.starts_with(k) || key.contains(k) {
            return *p;
        }
    }
    ModelPricing { input_per_million: 0.0, output_per_million: 0.0 }
}

const PRICING: &[(&str, ModelPricing)] = &[
    // OpenAI
    ("gpt-5.5",        ModelPricing { input_per_million: 5.0,    output_per_million: 30.0 }),
    ("gpt-5.4",        ModelPricing { input_per_million: 2.5,    output_per_million: 15.0 }),
    ("gpt-5.4-mini",   ModelPricing { input_per_million: 0.75,   output_per_million: 4.5  }),
    ("gpt-5.4-nano",   ModelPricing { input_per_million: 0.10,   output_per_million: 0.40 }),
    ("gpt-oss-20b",    ModelPricing { input_per_million: 0.0,    output_per_million: 0.0  }), // local, free
    ("gpt-oss-120b",   ModelPricing { input_per_million: 0.0,    output_per_million: 0.0  }),
    // Anthropic (OpenAI-compat endpoint)
    ("claude-fable-5",  ModelPricing { input_per_million: 10.0,   output_per_million: 50.0 }),
    ("claude-opus-4-8", ModelPricing { input_per_million: 5.0,    output_per_million: 25.0 }),
    ("claude-sonnet-5", ModelPricing { input_per_million: 3.0,    output_per_million: 15.0 }),
    ("claude-haiku-4-5",ModelPricing { input_per_million: 1.0,    output_per_million: 5.0  }),
    // Ollama / local — always free
    ("qwen",           ModelPricing { input_per_million: 0.0,    output_per_million: 0.0  }),
    ("llama",          ModelPricing { input_per_million: 0.0,    output_per_million: 0.0  }),
    ("gemma",          ModelPricing { input_per_million: 0.0,    output_per_million: 0.0  }),
    ("mistral",        ModelPricing { input_per_million: 0.0,    output_per_million: 0.0  }),
];

/// Estimate the cost of a request in USD. Returns 0.0 for unknown
/// models (the UI should flag those).
pub fn estimate_cost(model: &str, prompt_tokens: u32, completion_tokens: u32) -> f64 {
    let p = pricing_for(model);
    let input_cost = (prompt_tokens as f64 / 1_000_000.0) * p.input_per_million;
    let output_cost = (completion_tokens as f64 / 1_000_000.0) * p.output_per_million;
    input_cost + output_cost
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_models_have_pricing() {
        assert_eq!(pricing_for("gpt-5.4-mini").input_per_million, 0.75);
        assert_eq!(pricing_for("claude-sonnet-5").output_per_million, 15.0);
    }

    #[test]
    fn unknown_models_fall_back_to_zero() {
        assert_eq!(estimate_cost("foo-bar", 1_000_000, 1_000_000), 0.0);
    }

    #[test]
    fn cost_math() {
        // 1M input tokens of gpt-5.4-mini + 100k output = $0.75 + $0.45 = $1.20
        let cost = estimate_cost("gpt-5.4-mini", 1_000_000, 100_000);
        assert!((cost - 1.20).abs() < 0.001, "got {cost}");
    }

    #[test]
    fn case_insensitive() {
        assert_eq!(pricing_for("GPT-5.4-MINI").input_per_million, 0.75);
    }

    #[test]
    fn ollama_is_free() {
        assert_eq!(estimate_cost("qwen2.5-coder:32b", 1_000_000, 1_000_000), 0.0);
    }
}
