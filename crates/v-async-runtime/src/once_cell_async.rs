/// Abstraction for asynchronous version of `std::cell:OnceCell`.
pub trait OnceCellAsync<T: Send + Sync + 'static>: Default + Send + Sync {
    /// Creates a new instance of `OnceCellAsync`.
    fn from(val: T) -> Self;

    /// Gets the value if it has been initialized, otherwise returns `None`.
    fn get(&self) -> Option<&T>;

    /// Gets the value if it has been initialized, otherwise initializes it using the provided function.
    ///
    /// Arguments:
    ///
    /// * `f`: An initializer function that returns a future that resolves to the value to be stored in the cell.
    fn get_or_init<F, Fut>(&self, f: F) -> impl Future<Output = &T> + Send
    where
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = T> + Send;

    /// Gets the value if it has been initialized, otherwise initializes it using the provided function.
    ///
    /// Arguments:
    ///
    /// * `f`: An initializer function that returns a future that resolves to a `Result` containing the value to be stored in the cell or an  of initialization error.
    ///
    fn get_or_try_init<E, F, Fut>(&self, f: F) -> impl Future<Output = Result<&T, E>> + Send
    where
        F: FnOnce() -> Fut + Send,
        Fut: Future<Output = Result<T, E>> + Send;

    /// Takes the value from the cell, leaving it uninitialized.
    fn take(&mut self) -> Option<T>;
}
