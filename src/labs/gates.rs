//! The runtime gate of each Labs feature: whether this process has its
//! switch on, this build ships it, this OS has it, and no managed policy
//! locks it. All four checks are folded into the switch bank in `super`.

use super::*;
