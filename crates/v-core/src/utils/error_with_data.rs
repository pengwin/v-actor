use std::{error::Error, fmt::Debug};

/// Represents error with returned data. Used to return send payload for retry
pub struct ErrWithData<T, E: Error> {
    /// The error that occurred.
    pub error: E,
    /// The data that was returned with the error.
    pub data: Option<T>,
}

impl<T, E: Error> Debug for ErrWithData<T, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ErrWithData")
            .field("error", &self.error)
            .field("data", &self.data.as_ref().map(|_| "Some"))
            .finish()
    }
}

impl<T, E: Error> ErrWithData<T, E> {
    /// Creates a new `ErrorWithData` instance.
    ///
    /// # Arguments
    ///
    /// * `error` - The error that occurred.
    /// * `data` - The data that was returned with the error.
    pub const fn new(error: E, data: Option<T>) -> Self {
        Self { error, data }
    }

    /// Converts self with different error
    pub fn into_self<E2: Error>(self) -> ErrWithData<T, E2>
    where
        E: Into<E2>,
    {
        ErrWithData {
            error: self.error.into(),
            data: self.data,
        }
    }

    /// Converts error
    pub fn from_err<E2: Error>(err: E2) -> Self
    where
        E: From<E2>,
    {
        Self {
            error: err.into(),
            data: None,
        }
    }

    /// Converts error with data
    pub fn try_from_data<T2>(e: ErrWithData<T2, E>) -> Self
    where
        T: TryFrom<T2, Error = T>,
    {
        let data = e
            .data
            .map(|data| data.try_into().ok())
            .and_then(|data| data);
        Self::new(e.error, data)
    }
}

impl<T, E, E2: Error> From<(Option<T>, E2)> for ErrWithData<T, E>
where
    E: Error + From<E2>,
{
    fn from(value: (Option<T>, E2)) -> Self {
        Self {
            error: value.1.into(),
            data: value.0,
        }
    }
}

impl<T, E, E2: Error> From<(T, E2)> for ErrWithData<T, E>
where
    E: Error + From<E2>,
{
    fn from(value: (T, E2)) -> Self {
        (Some(value.0), value.1).into()
    }
}
