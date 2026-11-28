use crate::config::context::Context;
use crate::config::extractor::Extractor;
use crate::config::extractor::ExtractorError;
use crate::config::extractor::n64;
use crate::config::extractor::opt;
use crate::config::extractor::val;
use crate::config::parser::DataType;
use crate::config::parser::ParseResult;
use crate::config::parser::Parser;
use crate::config::parser::UnexpectedDataType;
use crate::toml::toml_span::DespanExt;
use crate::toml::toml_span::Span;
use crate::toml::toml_span::Spanned;
use crate::toml::toml_value::Value;
use indexmap::IndexMap;
use std::time::Duration;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum IdleParserError {
    #[error(transparent)]
    Expected(#[from] UnexpectedDataType),
    #[error(transparent)]
    Extract(#[from] ExtractorError),
}

pub struct IdleParser<'a, 'b, 'c>(pub &'a Context<'b, 'c>);

pub struct Idle {
    pub timeout: Option<Duration>,
    pub grace_period: Option<Duration>,
    pub fade_period: Option<Duration>,
}

impl Parser for IdleParser<'_, '_, '_> {
    type Value = Idle;
    type Error = IdleParserError;
    const EXPECTED: &'static [DataType] = &[DataType::Table];

    fn parse_table(
        &mut self,
        span: Span,
        table: &IndexMap<Spanned<String>, Spanned<Value>>,
    ) -> ParseResult<Self> {
        let mut ext = Extractor::new(self.0, span, table);
        let (
            minutes, //
            seconds,
            grace_period_val,
            fade_period_val,
        ) = ext.extract((
            opt(n64("minutes")),
            opt(n64("seconds")),
            opt(val("grace-period")),
            opt(val("fade-period")),
        ))?;
        let mut timeout = None;
        if minutes.is_some() || seconds.is_some() {
            timeout = Some(parse_duration(&minutes, &seconds));
        }
        let mut grace_period = None;
        if let Some(gp) = grace_period_val {
            grace_period = Some(gp.parse(&mut GracePeriodParser(self.0))?);
        }
        let mut fade_period = None;
        if let Some(gp) = fade_period_val {
            fade_period = Some(gp.parse(&mut FadePeriodParser(self.0))?);
        }
        Ok(Idle {
            timeout,
            grace_period,
            fade_period,
        })
    }
}

struct GracePeriodParser<'a, 'b, 'c>(pub &'a Context<'b, 'c>);

impl Parser for GracePeriodParser<'_, '_, '_> {
    type Value = Duration;
    type Error = IdleParserError;
    const EXPECTED: &'static [DataType] = &[DataType::Table];

    fn parse_table(
        &mut self,
        span: Span,
        table: &IndexMap<Spanned<String>, Spanned<Value>>,
    ) -> ParseResult<Self> {
        let mut ext = Extractor::new(self.0, span, table);
        let (
            minutes, //
            seconds,
        ) = ext.extract((
            opt(n64("minutes")), //
            opt(n64("seconds")),
        ))?;
        let grace_period = parse_duration(&minutes, &seconds);
        Ok(grace_period)
    }
}

struct FadePeriodParser<'a, 'b, 'c>(pub &'a Context<'b, 'c>);

impl Parser for FadePeriodParser<'_, '_, '_> {
    type Value = Duration;
    type Error = IdleParserError;
    const EXPECTED: &'static [DataType] = &[DataType::Table];

    fn parse_table(
        &mut self,
        span: Span,
        table: &IndexMap<Spanned<String>, Spanned<Value>>,
    ) -> ParseResult<Self> {
        let mut ext = Extractor::new(self.0, span, table);
        let (seconds, milliseconds) = ext.extract((
            opt(n64("seconds")), //
            opt(n64("milliseconds")),
        ))?;
        let fade_period = Duration::from_millis(
            seconds
                .despan()
                .unwrap_or_default()
                .saturating_mul(1_000)
                .saturating_add(milliseconds.despan().unwrap_or_default()),
        );
        Ok(fade_period)
    }
}

fn parse_duration(minutes: &Option<Spanned<u64>>, seconds: &Option<Spanned<u64>>) -> Duration {
    Duration::from_secs(
        minutes.despan().unwrap_or_default() * 60 + seconds.despan().unwrap_or_default(),
    )
}
