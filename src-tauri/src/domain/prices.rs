//! What each model costs in the API, as of January 2027. From
//! https://platform.claude.com/docs/en/about-claude/pricing and
//! https://developers.openai.com/api/docs/pricing.

use crate::domain::tokens::Tokens;

/// In dollars per million tokens.
struct Price {
    model: &'static str,
    input: f64,
    cache_read: f64,
    output: f64,
    long: Option<Long>,
}

/// For a request whose prompt has more tokens than `over`.
#[derive(Clone, Copy)]
struct Long {
    over: i64,
    /// Times the price of everything in the prompt.
    prompt: f64,
    output: f64,
}

/// Times the price of the input. The same for Claude and GPT.
const CACHE_WRITE: f64 = 1.25;
/// Only for Claude: Codex does not say which writes are kept for longer.
const CACHE_WRITE_LONG: f64 = 2.0;
/// Times every price.
const FAST: f64 = 2.0;

const HAIKU_LONG: Option<Long> = Some(Long {
    over: 100_000,
    prompt: 5.0,
    output: 5.0,
});
const GPT_LONG: Option<Long> = Some(Long {
    over: 272_000,
    prompt: 2.0,
    output: 1.5,
});

const PRICES: &[Price] = &[
    price("claude-fable-5-2", 8.0, 0.2, 40.0, None),
    price("claude-mythos-5-2", 8.0, 0.2, 40.0, None),
    price("claude-fable-5-1", 10.0, 0.25, 50.0, None),
    price("claude-mythos-5-1", 10.0, 0.25, 50.0, None),
    price("claude-fable-5", 10.0, 1.0, 50.0, None),
    price("claude-mythos-5", 10.0, 1.0, 50.0, None),
    price("claude-opus-5-6", 4.0, 0.2, 20.0, None),
    price("claude-opus-5-5", 4.0, 0.2, 20.0, None),
    price("claude-opus-5", 5.0, 0.5, 25.0, None),
    price("claude-opus-4-8", 5.0, 0.5, 25.0, None),
    price("claude-opus-4-7", 5.0, 0.5, 25.0, None),
    price("claude-opus-4-6", 5.0, 0.5, 25.0, None),
    price("claude-opus-4-5", 5.0, 0.5, 25.0, None),
    price("claude-opus-4-1", 15.0, 1.5, 75.0, None),
    price("claude-opus-4", 15.0, 1.5, 75.0, None),
    price("claude-sonnet-5-6", 2.0, 0.1, 10.0, None),
    price("claude-sonnet-5-5", 2.0, 0.1, 10.0, None),
    price("claude-sonnet-5", 2.0, 0.2, 10.0, None),
    price("claude-sonnet-4-6", 3.0, 0.3, 15.0, None),
    price("claude-sonnet-4-5", 3.0, 0.3, 15.0, None),
    price("claude-sonnet-4", 3.0, 0.3, 15.0, None),
    price("claude-haiku-5-5", 0.1, 0.01, 0.5, HAIKU_LONG),
    price("claude-haiku-4-5", 1.0, 0.1, 5.0, None),
    price("gpt-6.3-astra", 8.0, 0.4, 40.0, GPT_LONG),
    price("gpt-6.2-astra", 8.0, 0.4, 40.0, GPT_LONG),
    price("gpt-6-astra", 10.0, 1.0, 50.0, GPT_LONG),
    price("gpt-6.2-sol", 2.0, 0.1, 10.0, GPT_LONG),
    price("gpt-6.1-sol", 2.0, 0.1, 10.0, GPT_LONG),
    price("gpt-6-sol", 2.0, 0.2, 10.0, GPT_LONG),
    price("gpt-6.1-terra", 1.0, 0.05, 5.0, GPT_LONG),
    price("gpt-6-luna", 0.1, 0.01, 0.5, GPT_LONG),
    price("gpt-5.6-sol", 5.0, 0.5, 30.0, GPT_LONG),
    price("gpt-5.6-terra", 2.0, 0.2, 12.0, GPT_LONG),
    price("gpt-5.6-luna", 0.2, 0.02, 1.2, GPT_LONG),
    price("gpt-5.5", 5.0, 0.5, 30.0, GPT_LONG),
    price("gpt-5.4", 2.5, 0.25, 15.0, GPT_LONG),
    price("gpt-5.4-mini", 0.75, 0.075, 4.5, None),
    price("gpt-5.4-nano", 0.2, 0.02, 1.25, None),
    price("gpt-5.3-codex", 1.75, 0.175, 14.0, None),
    price("gpt-5.2", 1.75, 0.175, 14.0, None),
    price("gpt-5.1", 1.25, 0.125, 10.0, None),
];

const fn price(
    model: &'static str,
    input: f64,
    cache_read: f64,
    output: f64,
    long: Option<Long>,
) -> Price {
    Price {
        model,
        input,
        cache_read,
        output,
        long,
    }
}

/// In dollars.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Cost {
    pub input: f64,
    pub cache_write: f64,
    pub cache_read: f64,
    pub output: f64,
}

/// Whether a prompt of this size has the higher price of the model.
pub fn is_long(model: &str, prompt: i64) -> bool {
    find(model)
        .and_then(|price| price.long)
        .is_some_and(|long| prompt > long.over)
}

/// `None` for a model without a known price.
pub fn cost(model: &str, is_fast: bool, is_long: bool, tokens: &Tokens) -> Option<Cost> {
    let price = find(model)?;
    let (mut prompt, mut output) = match price.long {
        Some(long) if is_long => (long.prompt, long.output),
        _ => (1.0, 1.0),
    };
    if is_fast {
        prompt *= FAST;
        output *= FAST;
    }
    let dollars = |tokens: i64, price: f64| tokens as f64 * price / 1e6;
    let writes = dollars(tokens.cache_write, price.input * CACHE_WRITE)
        + dollars(tokens.cache_write_long, price.input * CACHE_WRITE_LONG);
    Some(Cost {
        input: dollars(tokens.input, price.input * prompt),
        cache_write: writes * prompt,
        cache_read: dollars(tokens.cache_read, price.cache_read * prompt),
        output: dollars(tokens.output, price.output * output),
    })
}

fn find(model: &str) -> Option<&'static Price> {
    let model = base_name(model);
    PRICES.iter().find(|price| price.model == model)
}

/// Without what may come after the name: `[1m]`, or a date such as `-20251001`.
fn base_name(model: &str) -> &str {
    let model = model.split('[').next().unwrap_or(model);
    match model.rsplit_once('-') {
        Some((name, date)) if date.len() == 8 && date.bytes().all(|b| b.is_ascii_digit()) => name,
        _ => model,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MILLION: Tokens = Tokens {
        input: 1_000_000,
        cache_write: 1_000_000,
        cache_write_long: 1_000_000,
        cache_read: 1_000_000,
        output: 1_000_000,
    };

    #[track_caller]
    fn check(cost: Option<Cost>, [input, cache_write, cache_read, output]: [f64; 4]) {
        let cost = cost.unwrap();
        for (found, expected) in [
            (cost.input, input),
            (cost.cache_write, cache_write),
            (cost.cache_read, cache_read),
            (cost.output, output),
        ] {
            assert!((found - expected).abs() < 1e-9, "{found} != {expected}");
        }
    }

    #[test]
    fn each_kind_of_token_has_its_price() {
        let opus = cost("claude-opus-5-6", false, false, &MILLION);
        check(opus, [4.0, 5.0 + 8.0, 0.2, 20.0]);
        let fast = cost("claude-opus-5-6", true, false, &MILLION);
        check(fast, [8.0, 10.0 + 16.0, 0.4, 40.0]);
    }

    #[test]
    fn a_long_prompt_may_cost_more() {
        assert!(!is_long("claude-haiku-5-5", 100_000));
        assert!(is_long("claude-haiku-5-5", 100_001));
        assert!(!is_long("claude-opus-5-6", 900_000));
        let haiku = cost("claude-haiku-5-5", false, true, &MILLION);
        check(haiku, [0.5, 0.625 + 1.0, 0.05, 2.5]);
        let tokens = Tokens {
            cache_write_long: 0,
            ..MILLION
        };
        let astra = cost("gpt-6-astra", false, true, &tokens);
        check(astra, [20.0, 25.0, 2.0, 75.0]);
    }

    #[test]
    fn knows_the_other_names_of_a_model() {
        for name in ["claude-haiku-4-5-20251001", "claude-haiku-4-5[1m]"] {
            check(cost(name, false, false, &MILLION), [1.0, 3.25, 0.1, 5.0]);
        }
        assert_eq!(cost("claude-opus-9", false, false, &MILLION), None);
    }
}
