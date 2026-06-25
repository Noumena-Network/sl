/*
 * Copyright (c) Meta Platforms, Inc. and affiliates.
 *
 * This source code is licensed under the MIT license found in the
 * LICENSE file in the root directory of this source tree.
 */

pub fn into_local_anyhow<T, E>(result: Result<T, E>) -> anyhow::Result<T>
where
    E: std::fmt::Display,
{
    result.map_err(|err| anyhow::Error::msg(format!("{err:#}")))
}

pub trait MapDagError<T> {
    fn context(self, message: &'static str) -> dag::Result<T>;
    fn with_context(self, func: impl Fn() -> String) -> dag::Result<T>;
}

impl<T, E> MapDagError<T> for Result<T, E>
where
    E: std::fmt::Display,
{
    fn context(self, message: &'static str) -> dag::Result<T> {
        self.map_err(|err| dag::errors::BackendError::Generic(format!("{message}: {err:#}")).into())
    }
    fn with_context(self, func: impl Fn() -> String) -> dag::Result<T> {
        self.map_err(|err| {
            dag::errors::BackendError::Generic(format!("{}: {err:#}", func())).into()
        })
    }
}
