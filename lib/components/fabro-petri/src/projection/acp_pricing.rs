//! Catalog prices for ACP stages whose agent reports tokens but no cost.
//!
//! Claude Code's ACP agent reports what a session cost; Codex and
//! Antigravity report only their tokens. A stage that ends with tokens, the
//! model its session ran (the stage's `model`) and no reported cost is
//! priced here at the catalog's list rates for that model, as a
//! [`CostSource::Catalog`] cost, so every ACP stage of a run shows one.
//!
//! The rates are the catalog's base rates, never its long-context tier: an
//! ACP stage's tokens are the sum of every call of its session, and the sum
//! crosses a long-context threshold that no single call may have crossed.
//! As in the catalog's own estimate, each token bucket is priced once,
//! reasoning at the output rate, and a non-empty bucket the catalog does not
//! price leaves the stage without a cost rather than with a wrong one.
//!
//! The catalog is lithos' built-in one plus `acp_models.toml`: the models
//! the subscription agents run that the built-in catalog does not list yet
//! (Antigravity's Gemini 4 line), at the rates OpenRouter's model list
//! publishes.
//! It is fixed at build time, so a view folds the same wherever it is
//! folded.

use std::sync::LazyLock;

use fabro_types::ModelRef;
use lithos_llm::catalog::{Catalog, Pricing};
use lithos_llm::types::{Cost, CostSource, TokenCounts};
use tracing::warn;

/// Models the ACP agents run that lithos' built-in catalog does not list.
const ACP_MODELS: &str = include_str!("acp_models.toml");

static CATALOG: LazyLock<Option<Catalog>> = LazyLock::new(|| {
    let catalog = Catalog::builder()
        .with_builtin()
        .toml_layer("acp models", ACP_MODELS)
        .and_then(|builder| builder.build());
    catalog
        .inspect_err(|error| warn!(%error, "ACP pricing catalog failed to build"))
        .ok()
});

/// The list-price cost of `tokens` on `model`, when the catalog knows the
/// model and prices every bucket the tokens use.
pub(super) fn catalog_cost(model: &ModelRef, tokens: TokenCounts) -> Option<Cost> {
    let catalog = CATALOG.as_ref()?;
    // An ACP stage's model carries its thought level, `model[effort]`; the
    // catalog prices the model.
    let id = model.model_id.as_str();
    let id = id.split_once('[').map_or(id, |(model, _)| model);
    let pricing = catalog
        .enabled_provider(model.provider.as_str())?
        .offering(id)?
        .model
        .pricing()?;
    base_rate_cost(&pricing, tokens)
}

/// `tokens` at `pricing`'s base rates, in micro-dollars.
fn base_rate_cost(pricing: &Pricing, tokens: TokenCounts) -> Option<Cost> {
    let bucket = |count: u64, rate: Option<u64>| -> Option<u128> {
        if count == 0 {
            return Some(0);
        }
        Some(u128::from(count) * u128::from(rate?))
    };
    let cache_write = tokens.cache_write.saturating_add(tokens.long_cache_write);
    let long_cache_write_rate = pricing
        .long_cache_write_usd_micros_per_million
        .or(pricing.cache_write_usd_micros_per_million);
    let short_cache_write = cache_write.saturating_sub(tokens.long_cache_write);
    let total = bucket(tokens.input, pricing.input_usd_micros_per_million)?
        + bucket(tokens.output, pricing.output_usd_micros_per_million)?
        + bucket(tokens.reasoning, pricing.output_usd_micros_per_million)?
        + bucket(tokens.cache_read, pricing.cached_input_usd_micros_per_million)?
        + bucket(short_cache_write, pricing.cache_write_usd_micros_per_million)?
        + bucket(tokens.long_cache_write, long_cache_write_rate)?;
    let usd_micros = u64::try_from((total + 500_000) / 1_000_000).ok()?;
    Some(Cost {
        usd_micros,
        source: CostSource::Catalog,
    })
}

#[cfg(test)]
mod tests {
    use lithos_llm::catalog::{ModelId, ProviderId};

    use super::*;

    fn model(provider: &str, model: &str) -> ModelRef {
        ModelRef::new(ProviderId::new(provider), ModelId::new(model))
    }

    fn tokens(input: u64, output: u64, reasoning: u64, cache_read: u64) -> TokenCounts {
        TokenCounts {
            input,
            output,
            reasoning,
            cache_read,
            ..TokenCounts::default()
        }
    }

    #[test]
    fn codex_tokens_are_priced_at_the_base_rates() {
        // GPT-6.2 Sol: $2 in, $10 out, $0.10 cached. The session's sum is
        // far past the 272k long-context threshold, which must not apply.
        let cost = catalog_cost(
            &model("openai", "gpt-6.2-sol"),
            tokens(1_000_000, 100_000, 10_000, 1_000_000),
        )
        .unwrap();
        assert_eq!(cost.usd_micros, 2_000_000 + 1_000_000 + 100_000 + 100_000);
        assert_eq!(cost.source, CostSource::Catalog);
    }

    #[test]
    fn antigravity_tokens_are_priced_under_the_google_provider() {
        // Gemini 4 Neon: $3 in, $15 out, $0.15 cached.
        let cost = catalog_cost(
            &model("google", "gemini-4-neon"),
            tokens(1_000_000, 1_000_000, 0, 1_000_000),
        )
        .unwrap();
        assert_eq!(cost.usd_micros, 3_000_000 + 15_000_000 + 150_000);
    }

    #[test]
    fn every_gemini_4_model_antigravity_offers_is_priced() {
        for name in ["neon", "carbon", "hydrogen", "argon"] {
            let id = format!("gemini-4-{name}[high]");
            assert!(
                catalog_cost(&model("google", &id), tokens(1, 1, 1, 1)).is_some(),
                "{id} has no price"
            );
        }
    }

    #[test]
    fn the_thought_level_does_not_change_the_price() {
        let tokens = tokens(1_000_000, 0, 0, 0);
        assert_eq!(
            catalog_cost(&model("openai", "gpt-6.2-sol[high]"), tokens),
            catalog_cost(&model("openai", "gpt-6.2-sol"), tokens),
        );
    }

    #[test]
    fn an_unknown_model_has_no_cost() {
        assert_eq!(
            catalog_cost(&model("openai", "no-such-model"), tokens(1, 1, 0, 0)),
            None
        );
        assert_eq!(
            catalog_cost(&model("unknown", "gpt-6.2-sol"), tokens(1, 1, 0, 0)),
            None
        );
    }

    #[test]
    fn a_bucket_without_a_rate_leaves_no_cost() {
        let pricing = Pricing {
            input_usd_micros_per_million: Some(1_000_000),
            output_usd_micros_per_million: Some(1_000_000),
            cached_input_usd_micros_per_million: None,
            cache_write_usd_micros_per_million: None,
            long_cache_write_usd_micros_per_million: None,
            long_context: None,
            speed: None,
        };
        assert!(base_rate_cost(&pricing, tokens(10, 10, 0, 0)).is_some());
        assert_eq!(base_rate_cost(&pricing, tokens(10, 10, 0, 5)), None);
    }
}
