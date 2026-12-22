//! Compile-time hints for methods that `#[derive(Orm)]` leaves out because a
//! Cargo feature of this crate is off.
//!
//! A call to one fails with "no method named ..", and the compiler then looks
//! for a trait that has the method and suggests importing it. The traits here
//! are what it finds: their names say what to enable, and a call after the
//! import fails with a message that says it in full. They are neither
//! implemented by the derive nor in scope anywhere, so an application's own
//! method of the same name is not affected.

/// Stands for a feature that is off; implements nothing.
pub struct FeatureIsOff;

#[diagnostic::on_unimplemented(
    message = "`#[derive(Orm)]` generates this method only with the `redis` feature of `rullst-orm`",
    label = "enable the `redis` feature",
    note = "in Cargo.toml, add `redis` to the features of `rullst-orm`, or `orm-redis` to those of `rullst`, and remove the import of the trait that this error names"
)]
#[cfg(not(feature = "redis"))]
pub trait RedisIsOn<'a> {}

#[diagnostic::on_unimplemented(
    message = "`#[derive(Orm)]` generates this method only with the `ai` feature of `rullst-orm`",
    label = "enable the `ai` feature",
    note = "it also needs an `#[orm(embedding_for = \"..\")]` field; in Cargo.toml, depend on `rullst-orm` with the `ai` feature and on `rullst-ai`, and remove the import of the trait that this error names"
)]
#[cfg(not(feature = "ai"))]
pub trait AiIsOn<'a> {}

// `for<'a>` keeps each bound, which never holds, from being an error here.

/// The model methods of the `redis` feature.
#[cfg(not(feature = "redis"))]
pub trait EnableTheRedisFeatureOfRullstOrm {
    fn save_to_redis(&self)
    where
        for<'a> FeatureIsOff: RedisIsOn<'a>,
    {
    }
    fn get_from_redis<I>(_id: I)
    where
        for<'a> FeatureIsOff: RedisIsOn<'a>,
    {
    }
    fn increment_redis_field<I, F>(_id: I, _field: F, _amount: i64)
    where
        for<'a> FeatureIsOff: RedisIsOn<'a>,
    {
    }
}

#[cfg(not(feature = "redis"))]
impl<T: crate::RullstModel> EnableTheRedisFeatureOfRullstOrm for T {}

/// The query builder method of the `redis` feature.
#[cfg(not(feature = "redis"))]
pub mod query {
    use super::{FeatureIsOff, RedisIsOn};

    pub trait EnableTheRedisFeatureOfRullstOrm: Sized {
        // No call to it compiles, so no test can tell what the body returns.
        #[cfg_attr(mutants, mutants::skip)]
        fn remember(self, _seconds: usize) -> Self
        where
            for<'a> FeatureIsOff: RedisIsOn<'a>,
        {
            self
        }
    }

    impl<T: crate::SubqueryBuilder> EnableTheRedisFeatureOfRullstOrm for T {}
}

/// The model method of the `ai` feature.
#[cfg(not(feature = "ai"))]
pub trait EnableTheAiFeatureOfRullstOrm {
    fn save_with_embedding<C>(&mut self, _client: &C)
    where
        for<'a> FeatureIsOff: AiIsOn<'a>,
    {
    }
}

#[cfg(not(feature = "ai"))]
impl<T: crate::RullstModel> EnableTheAiFeatureOfRullstOrm for T {}
