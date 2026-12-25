// -*- coding: utf-8 -*-
//
// Iterator Peekable with multi-forward-peek and multi-backward-peek
//
// Copyright 2024 - 2026 Michael Büsch <m@bues.ch>
//
// Licensed under the Apache License version 2.0
// or the MIT license, at your option.
// SPDX-License-Identifier: Apache-2.0 OR MIT
//

//! Iterator Peekable with multi-forward-peek and multi-backward-peek
//!
//! This crate is `#![no_std]`, does not heap-allocate and does not contain `unsafe` code.
//!
//! The [Iterator::Item] must implement [Clone].
//!
//! ```
//! use peekable_fwd_bwd::Peekable;
//!
//! let array = [10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25];
//!
//! const BWD_SIZE: usize = 2; // size of backward peek buffer.
//! const FWD_SIZE: usize = 8; // size of forward peek buffer.
//!
//! let mut iter = Peekable::<_, BWD_SIZE, FWD_SIZE>::new(&array);
//!
//! assert_eq!(iter.next(), Some(&10));
//! assert_eq!(iter.next(), Some(&11));
//!
//! // forward peek into the future.
//! assert_eq!(iter.peek(), Some(&&12));
//! assert_eq!(iter.peek_nth(0), Some(&&12));
//! assert_eq!(iter.peek_nth(1), Some(&&13));
//! assert_eq!(iter.peek_nth(8), None); // FWD_SIZE too small.
//!
//! assert_eq!(iter.next(), Some(&12));
//!
//! // backward peek into the past.
//! assert_eq!(iter.peek_bwd(), Some(&&12));
//! assert_eq!(iter.peek_bwd_nth(0), Some(&&12));
//! assert_eq!(iter.peek_bwd_nth(1), Some(&&11));
//! assert_eq!(iter.peek_bwd_nth(2), None); // BWD_SIZE too small.
//! ```

#![no_std]
#![forbid(unsafe_code)]

use arraydeque::{ArrayDeque, Wrapping};

/// Iterator Peekable with multi-forward-peek and multi-backward-peek
///
/// Generic parameters:
/// - `I`: An [Iterator]. The [Iterator::Item] must implement [Clone].
/// - `BWD_SIZE`: The size of the backward-peek buffer in elements. Zero disables backward peeking.
/// - `FWD_SIZE`: The size of the forward-peek buffer in elements. Zero disables forward peeking.
pub struct Peekable<I, const BWD_SIZE: usize, const FWD_SIZE: usize>
where
    I: Iterator,
    I::Item: Clone,
{
    iter: I,
    bwd_buf: Option<ArrayDeque<I::Item, BWD_SIZE, Wrapping>>,
    fwd_buf: Option<ArrayDeque<Option<I::Item>, FWD_SIZE, Wrapping>>,
}

impl<I, const BWD_SIZE: usize, const FWD_SIZE: usize> Peekable<I, BWD_SIZE, FWD_SIZE>
where
    I: Iterator,
    I::Item: Clone,
{
    /// Wrap an iterator or iterable into a new [Peekable].
    ///
    /// The [Iterator::Item]s must implement [Clone].
    /// The iterable's iterator type must match `I`:
    ///
    /// ```compile_fail
    /// // This will fail to compile because the iterator types do not match.
    /// let _ = peekable_fwd_bwd::Peekable::<core::ops::Range<i32>, 1, 2>::new([1, 2]);
    /// ```
    #[inline]
    pub fn new<II>(iter: II) -> Self
    where
        II: IntoIterator<IntoIter = I>,
    {
        Peekable {
            iter: iter.into_iter(),
            bwd_buf: if BWD_SIZE == 0 {
                None
            } else {
                Some(ArrayDeque::new())
            },
            fwd_buf: if FWD_SIZE == 0 {
                None
            } else {
                Some(ArrayDeque::new())
            },
        }
    }

    /// Peek the previous element that has last been returned from [Self::next].
    ///
    /// This does neiter advance this iterator nor increment any other internal cursor.
    ///
    /// Successive peeks will return the same element.
    /// See [Self::peek_bwd_nth] for peeking more than one element into the past.
    ///
    /// Returns None, if:
    /// - there was no call to [Self::next], yet, or
    /// - the backward peek buffer is too small to hold one element.
    #[inline]
    pub fn peek_bwd(&mut self) -> Option<&I::Item> {
        self.peek_bwd_nth(0)
    }

    /// Peek the next element.
    ///
    /// This does neiter advance this iterator nor increment any other internal cursor.
    ///
    /// Successive peeks will return the same element.
    /// See [Self::peek_fwd_nth] for peeking more than one element into the future.
    ///
    /// Returns None if the next element is None or `FWD_SIZE` is zero, even
    /// when the iterator has more elements.
    #[inline]
    pub fn peek_fwd(&mut self) -> Option<&I::Item> {
        self.peek_fwd_nth(0)
    }

    /// Alias for [Self::peek_fwd].
    ///
    /// Returns None if the next element is None or `FWD_SIZE` is zero.
    ///
    /// This function is just here to make this library more compatible with
    /// other Peekable implementations.
    #[inline]
    pub fn peek(&mut self) -> Option<&I::Item> {
        self.peek_fwd()
    }

    /// Peek the previous n-th element that has been returned from [Self::next].
    ///
    /// - 0 -> Returns the element from the last [Self::next] call.
    /// - 1 -> Returns the element from the previous to last [Self::next] call.
    /// - 2 -> etc ...
    /// - etc ...
    ///
    /// This does neiter advance this iterator nor increment any other internal cursor.
    ///
    /// Successive peeks at the same position will return the same element.
    ///
    /// Returns None, if:
    /// - there were not enough calls to [Self::next], yet, or
    /// - the backward peek buffer is too small to hold `i + 1` elements.
    #[inline]
    pub fn peek_bwd_nth(&mut self, i: usize) -> Option<&I::Item> {
        self.bwd_buf.as_ref().and_then(|buf| buf.get(i))
    }

    /// Peek the next n-th element.
    ///
    /// This does neiter advance this iterator nor increment any other internal cursor.
    ///
    /// Successive peeks at the same position will return the same element.
    ///
    /// Returns None if `i >= FWD_SIZE`, even if more elements remain, or if the
    /// inner iterator returns None at or before the n-th position. A peeked None
    /// is retained until [Self::next] returns it, even if the inner iterator can
    /// subsequently resume.
    ///
    /// ```
    /// use peekable_fwd_bwd::Peekable;
    ///
    /// let mut iter = Peekable::<_, 1, 2>::new([10, 20, 30]);
    /// assert_eq!(iter.peek_fwd_nth(2), None);
    /// assert_eq!(iter.peek_nth(2), None);
    /// assert_eq!(iter.peek_nth(1), Some(&20));
    /// assert_eq!(iter.next(), Some(10));
    /// ```
    pub fn peek_fwd_nth(&mut self, i: usize) -> Option<&I::Item> {
        let buf = self.fwd_buf.as_mut()?;
        if i < buf.capacity() {
            while buf.len() <= i {
                if matches!(buf.back(), Some(None)) {
                    return None;
                }
                buf.push_back(self.iter.next());
            }
            buf[i].as_ref()
        } else {
            None
        }
    }

    /// Alias for [Self::peek_fwd_nth].
    ///
    /// Returns None if `i >= FWD_SIZE` or the inner iterator returns None at
    /// or before the n-th position.
    ///
    /// This is function just here to make this library more compatible with
    /// other Peekable implementations.
    #[inline]
    pub fn peek_nth(&mut self, i: usize) -> Option<&I::Item> {
        self.peek_fwd_nth(i)
    }
}

impl<I, const BWD_SIZE: usize, const FWD_SIZE: usize> Iterator for Peekable<I, BWD_SIZE, FWD_SIZE>
where
    I: Iterator,
    I::Item: Clone,
{
    type Item = I::Item;

    fn next(&mut self) -> Option<Self::Item> {
        let item = match self.fwd_buf.as_mut().and_then(|buf| buf.pop_front()) {
            Some(item) => item,
            None => self.iter.next(),
        };
        if let (Some(item), Some(buf)) = (&item, &mut self.bwd_buf) {
            buf.push_front(item.clone());
        }
        item
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use core::{array::IntoIter, slice::Iter};

    struct Intermittent(IntoIter<Option<i32>, 5>);

    impl Iterator for Intermittent {
        type Item = i32;

        fn next(&mut self) -> Option<Self::Item> {
            self.0.next().flatten()
        }
    }

    fn intermittent() -> Intermittent {
        Intermittent([Some(1), None, Some(2), None, Some(3)].into_iter())
    }

    #[test]
    fn test_new_infers_iterator() {
        let mut annotated: Peekable<IntoIter<i32, 2>, 1, 2> = Peekable::<_, 1, 2>::new([1, 2]);
        assert_eq!(annotated.next(), Some(1));
        assert_eq!(annotated.peek(), Some(&2));

        let mut inferred = Peekable::<_, 1, 2>::new([3, 4]);
        assert_eq!(inferred.next(), Some(3));
        assert_eq!(inferred.peek(), Some(&4));
    }

    #[test]
    fn test_next_resumes_after_none() {
        let mut it = Peekable::<Intermittent, 2, 2>::new(intermittent());

        assert_eq!(it.next(), Some(1));
        assert_eq!(it.next(), None);
        assert_eq!(it.peek_bwd(), Some(&1));
        assert_eq!(it.next(), Some(2));
        assert_eq!(it.next(), None);
        assert_eq!(it.next(), Some(3));
        assert_eq!(it.peek_bwd_nth(1), Some(&2));
    }

    #[test]
    fn test_peek_preserves_none_until_consumed() {
        let mut it = Peekable::<Intermittent, 2, 4>::new(intermittent());

        assert_eq!(it.peek_nth(2), None);
        assert_eq!(it.peek_nth(3), None);
        assert_eq!(it.peek_nth(0), Some(&1));
        assert_eq!(it.peek_nth(1), None);
        assert_eq!(it.next(), Some(1));
        assert_eq!(it.peek(), None);
        assert_eq!(it.peek(), None);
        assert_eq!(it.next(), None);
        assert_eq!(it.peek(), Some(&2));
        assert_eq!(it.peek_nth(1), None);
        assert_eq!(it.next(), Some(2));
        assert_eq!(it.next(), None);
        assert_eq!(it.next(), Some(3));
    }

    #[test]
    fn test_single_forward_slot_preserves_none() {
        let mut it = Peekable::<Intermittent, 1, 1>::new(intermittent());

        assert_eq!(it.peek_nth(1), None);
        assert_eq!(it.next(), Some(1));
        assert_eq!(it.peek(), None);
        assert_eq!(it.peek(), None);
        assert_eq!(it.next(), None);
        assert_eq!(it.peek(), Some(&2));
        assert_eq!(it.next(), Some(2));
    }

    #[test]
    fn test_next() {
        let a = [1, 2, 3];
        let mut it = Peekable::<Iter<i32>, 4, 4>::new(&a);

        assert_eq!(it.next(), Some(&1));
        assert_eq!(it.next(), Some(&2));
        assert_eq!(it.next(), Some(&3));
        assert_eq!(it.next(), None);
        assert_eq!(it.next(), None);
        assert_eq!(it.next(), None);
    }

    #[test]
    fn test_peek_fwd() {
        let a = [1, 2, 3];
        let mut it = Peekable::<Iter<i32>, 4, 4>::new(&a);

        assert_eq!(it.peek(), Some(&&1));
        assert_eq!(it.peek(), Some(&&1));
        assert_eq!(it.peek_fwd(), Some(&&1));
        assert_eq!(it.peek_fwd_nth(0), Some(&&1));
        assert_eq!(it.peek_fwd_nth(1), Some(&&2));
        assert_eq!(it.peek_fwd_nth(2), Some(&&3));
        assert_eq!(it.peek_fwd_nth(3), None);
        assert_eq!(it.peek_fwd_nth(4), None);

        assert_eq!(it.next(), Some(&1));
        assert_eq!(it.peek(), Some(&&2));
        assert_eq!(it.peek_fwd_nth(1), Some(&&3));
    }

    #[test]
    fn test_peek_fwd_lim() {
        let a = [1, 2, 3, 4, 5, 6, 7, 8];
        let mut it = Peekable::<Iter<i32>, 2, 4>::new(&a);

        assert_eq!(it.peek_fwd_nth(0), Some(&&1));
        assert_eq!(it.peek_fwd_nth(1), Some(&&2));
        assert_eq!(it.peek_fwd_nth(2), Some(&&3));
        assert_eq!(it.peek_fwd_nth(3), Some(&&4));
        assert_eq!(it.peek_fwd_nth(4), None);
        assert_eq!(it.peek_fwd_nth(5), None);

        assert_eq!(it.next(), Some(&1));
        assert_eq!(it.peek_fwd_nth(0), Some(&&2));
        assert_eq!(it.peek_fwd_nth(1), Some(&&3));
        assert_eq!(it.peek_fwd_nth(2), Some(&&4));
        assert_eq!(it.peek_fwd_nth(3), Some(&&5));
        assert_eq!(it.peek_fwd_nth(4), None);
        assert_eq!(it.peek_fwd_nth(5), None);
    }

    #[test]
    fn test_peek_bwd() {
        let a = [1, 2, 3];
        let mut it = Peekable::<Iter<i32>, 4, 4>::new(&a);

        assert_eq!(it.peek_bwd(), None);
        assert_eq!(it.peek_bwd_nth(0), None);
        assert_eq!(it.peek_bwd_nth(1), None);

        assert_eq!(it.next(), Some(&1));
        assert_eq!(it.peek_bwd(), Some(&&1));
        assert_eq!(it.peek_bwd_nth(1), None);
        assert_eq!(it.peek_bwd_nth(2), None);

        assert_eq!(it.next(), Some(&2));
        assert_eq!(it.peek_bwd(), Some(&&2));
        assert_eq!(it.peek_bwd_nth(1), Some(&&1));
        assert_eq!(it.peek_bwd_nth(2), None);
    }

    #[test]
    fn test_peek_bwd_lim() {
        let a = [1, 2, 3, 4, 5, 6, 7, 8];
        let mut it = Peekable::<Iter<i32>, 2, 4>::new(&a);

        assert_eq!(it.next(), Some(&1));
        assert_eq!(it.next(), Some(&2));
        assert_eq!(it.next(), Some(&3));
        assert_eq!(it.peek_bwd_nth(0), Some(&&3));
        assert_eq!(it.peek_bwd_nth(1), Some(&&2));
        assert_eq!(it.peek_bwd_nth(2), None);
        assert_eq!(it.peek_bwd_nth(3), None);
    }

    #[test]
    fn test_zero_backward_capacity() {
        let mut it = Peekable::<_, 0, 2>::new([1, 2]);

        assert_eq!(it.peek_bwd(), None);
        assert_eq!(it.peek_bwd_nth(1), None);
        assert_eq!(it.peek_nth(1), Some(&2));
        assert_eq!(it.next(), Some(1));
        assert_eq!(it.peek_bwd(), None);
        assert_eq!(it.peek_bwd_nth(0), None);
        assert_eq!(it.next(), Some(2));
        assert_eq!(it.next(), None);
    }

    #[test]
    fn test_zero_forward_capacity() {
        let mut it = Peekable::<_, 2, 0>::new(intermittent());

        assert_eq!(it.peek(), None);
        assert_eq!(it.peek_fwd(), None);
        assert_eq!(it.peek_nth(0), None);
        assert_eq!(it.peek_fwd_nth(usize::MAX), None);
        assert_eq!(it.next(), Some(1));
        assert_eq!(it.peek_bwd(), Some(&1));
        assert_eq!(it.peek(), None);
        assert_eq!(it.next(), None);
        assert_eq!(it.peek_fwd(), None);
        assert_eq!(it.next(), Some(2));
        assert_eq!(it.peek_bwd_nth(1), Some(&1));
    }

    #[test]
    fn test_zero_buffer_capacities() {
        let mut it = Peekable::<_, 0, 0>::new([1, 2]);

        assert_eq!(it.peek(), None);
        assert_eq!(it.peek_bwd(), None);
        assert_eq!(it.next(), Some(1));
        assert_eq!(it.peek_nth(0), None);
        assert_eq!(it.peek_bwd_nth(0), None);
        assert_eq!(it.next(), Some(2));
        assert_eq!(it.next(), None);
    }
}

// vim: ts=4 sw=4 expandtab
