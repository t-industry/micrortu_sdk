//! An application whose block comes from a library, `my_blocks`.

#![cfg_attr(not(test), no_std)]

// The blocks' functions are exported from the library. `import_blocks!`
// links it; this makes sure it stays linked, whatever the crate refers to.
use my_blocks as _;

micrortu_sdk::import_blocks!(my_blocks::limit);

micrortu_sdk::app!(blocks = [limit]);
