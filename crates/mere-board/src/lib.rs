//! A rectangular grid of values addressed by row and column.
//!
//! The grid holds one value per cell and knows nothing of what the value means: a cell an
//! application may take away, or mark, is carried by the value itself (an `Option` or a field).
