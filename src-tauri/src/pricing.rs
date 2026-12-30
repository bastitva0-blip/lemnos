//! Model prices from the bundled `resources/pricing.json`.

use crate::model::Usage;
use serde::Deserialize;
use std::collections::HashMap;

/// Dollars per million tokens.
#[derive(Debug, Clone, Copy, Deserialize)]
struct Rates {
    input: f64,
    output: f64,
    cache_write_5m: f64,
    cache_write_1h: f64,
    cache_read: f64,
}

#[derive(Debug, Deserialize)]
struct Tier {
    above_input_tokens: u64,
    #[serde(flatten)]
    rates: Rates,
}

#[derive(Debug, Deserialize)]
struct ModelPrice {
    #[serde(flatten)]
    rates: Rates,
    context_window: u64,
    #[serde(default)]
    tiers: Vec<Tier>,
}

#[derive(Deserialize)]
struct PricingFile {
    models: HashMap<String, ModelPrice>,
}

pub struct Pricing {
    /// Sorted longest key first, so the most specific prefix matches.
    models: Vec<(String, ModelPrice)>,
}

impl Pricing {
    pub fn bundled() -> Self {
        Self::from_json(include_str!("../resources/pricing.json"))
            .expect("bundled pricing.json is valid")
    }

    pub fn from_json(json: &str) -> Result<Self, serde_json::Error> {
        let file: PricingFile = serde_json::from_str(json)?;
        let mut models: Vec<_> = file.models.into_iter().collect();
        models.sort_by(|a, b| b.0.len().cmp(&a.0.len()).then_with(|| a.0.cmp(&b.0)));
        Ok(Self { models })
    }

    fn find(&self, model: &str) -> Option<&ModelPrice> {
        self.models
            .iter()
            .find(|(key, _)| model.starts_with(key.as_str()))
            .map(|(_, p)| p)
    }

    /// Cost in USD of one API response. `None` for a model without a known price.
    pub fn cost(&self, model: &str, u: &Usage) -> Option<f64> {
        let price = self.find(model)?;
        // shortcut: cached tokens count toward a tier threshold; revisit if priced Haiku costs drift from Claude Code's own totals.
        let rates = price
            .tiers
            .iter()
            .filter(|t| u.prompt_tokens() > t.above_input_tokens)
            .max_by_key(|t| t.above_input_tokens)
            .map_or(&price.rates, |t| &t.rates);
        let dollars = u.input as f64 * rates.input
            + u.output as f64 * rates.output
            + u.cache_read as f64 * rates.cache_read
            + u.cache_write_5m as f64 * rates.cache_write_5m
            + u.cache_write_1h as f64 * rates.cache_write_1h;
        Some(dollars / 1_000_000.0)
    }

    pub fn context_window(&self, model: &str) -> Option<u64> {
        self.find(model).map(|p| p.context_window)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const JSON: &str = r#"{ "models": {
        "claude-opus": { "input": 1, "output": 1, "cache_write_5m": 1, "cache_write_1h": 1, "cache_read": 1, "context_window": 200000 },
        "claude-opus-5-5": { "input": 4, "output": 20, "cache_write_5m": 5, "cache_write_1h": 8, "cache_read": 0.2, "context_window": 1000000 },
        "claude-haiku-5-5": { "input": 0.1, "output": 0.5, "cache_write_5m": 0.125, "cache_write_1h": 0.2, "cache_read": 0.01, "context_window": 1000000,
          "tiers": [ { "above_input_tokens": 100000, "input": 0.5, "output": 2.5, "cache_write_5m": 0.625, "cache_write_1h": 1, "cache_read": 0.05 } ] }
    } }"#;

    fn usage(input: u64, output: u64, cache_read: u64, w5: u64, w1: u64) -> Usage {
        Usage {
            input,
            output,
            cache_read,
            cache_write_5m: w5,
            cache_write_1h: w1,
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    #[test]
    fn prices_every_token_kind() {
        let p = Pricing::from_json(JSON).unwrap();
        let c = p
            .cost(
                "claude-opus-5-5",
                &usage(1_000_000, 1_000_000, 1_000_000, 1_000_000, 1_000_000),
            )
            .unwrap();
        assert!(close(c, 4.0 + 20.0 + 0.2 + 5.0 + 8.0), "{c}");
    }

    #[test]
    fn cache_writes_are_priced_by_duration_for_every_bundled_model() {
        let p = Pricing::bundled();
        for (model, price) in &p.models {
            let r = &price.rates;
            assert!(r.cache_write_1h > r.cache_write_5m, "{model}");
            // 50k tokens: below any long-context tier threshold.
            let w5 = p.cost(model, &usage(0, 0, 0, 50_000, 0)).unwrap() * 20.0;
            let w1 = p.cost(model, &usage(0, 0, 0, 0, 50_000)).unwrap() * 20.0;
            assert!(
                close(w5, r.cache_write_5m) && close(w1, r.cache_write_1h),
                "{model}"
            );
        }
    }

    #[test]
    fn sonnet_5_5_matches_the_published_rates() {
        // Published 2026-12-30: input 2, output 10, cache read 0.10 (0.05x input), 5m write 2.50, 1h write 4.
        let p = Pricing::bundled();
        let per_kind = |u: Usage| p.cost("claude-sonnet-5-5", &u).unwrap();
        assert!(close(per_kind(usage(1_000_000, 0, 0, 0, 0)), 2.0));
        assert!(close(per_kind(usage(0, 1_000_000, 0, 0, 0)), 10.0));
        assert!(close(per_kind(usage(0, 0, 1_000_000, 0, 0)), 0.1));
        assert!(close(per_kind(usage(0, 0, 0, 1_000_000, 0)), 2.5));
        assert!(close(per_kind(usage(0, 0, 0, 0, 1_000_000)), 4.0));
    }

    #[test]
    fn longest_prefix_wins_and_unknown_is_none() {
        let p = Pricing::from_json(JSON).unwrap();
        assert_eq!(
            p.context_window("claude-opus-5-5-20270101"),
            Some(1_000_000)
        );
        assert_eq!(p.context_window("claude-opus-9"), Some(200_000));
        assert_eq!(p.cost("claude-sonnet-5-6", &Usage::default()), None);
        assert_eq!(p.cost("<synthetic>", &Usage::default()), None);
    }

    #[test]
    fn tier_applies_per_request_above_threshold() {
        let p = Pricing::from_json(JSON).unwrap();
        let small = p
            .cost("claude-haiku-5-5", &usage(100_000, 1_000_000, 0, 0, 0))
            .unwrap();
        assert!(close(small, 0.01 + 0.5), "{small}");
        let large = p
            .cost("claude-haiku-5-5", &usage(50_000, 1_000_000, 60_000, 0, 0))
            .unwrap();
        assert!(close(large, 0.025 + 2.5 + 0.003), "{large}");
    }

    #[test]
    fn bundled_table_loads() {
        let p = Pricing::bundled();
        assert_eq!(p.context_window("claude-opus-5-6"), Some(1_000_000));
    }
}
