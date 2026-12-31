//! How many rows the next batch of an export reads. A batch whose items link too much is refused and read again with half of the rows
//! (issue #1565). Items that link many others often stand together, so the number that fitted is kept for a few batches before a larger
//! one is tried: otherwise nearly every second read would be one that is refused (issue #1632).

/// The batches that have to fit before the next one is twice as large.
const FITTED_TO_GROW: u32 = 4;

/// The rows of the next batch, and what is known about that number.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pace {
    rows: i64,
    most: i64,
    /// The batches in a row that fitted with this number.
    fitted: u32,
}

impl Pace {
    /// The largest batches, of `most` rows, until one is refused.
    pub fn up_to(most: i64) -> Pace {
        Pace {
            rows: most,
            most,
            fitted: 0,
        }
    }

    /// The rows to read.
    pub fn rows(self) -> i64 {
        self.rows
    }

    /// After a batch that was refused: half of the rows. None when it was a single one, which cannot be read in smaller parts.
    pub fn refused(self) -> Option<Pace> {
        let half = self.rows / 2;
        (half > 0).then_some(Pace {
            rows: half,
            fitted: 0,
            ..self
        })
    }

    /// After a batch that fitted: the same rows, or twice as many once enough batches fitted.
    pub fn fitted(self) -> Pace {
        let fitted = self.fitted + 1;
        if fitted < FITTED_TO_GROW {
            return Pace { fitted, ..self };
        }
        Pace {
            rows: (self.rows * 2).min(self.most),
            fitted: 0,
            ..self
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Pace;

    /// The rows of every read, refused ones included, of `batches` batches of items of which at most `fit` can be read at once.
    fn reads(mut pace: Pace, fit: i64, batches: usize) -> Vec<i64> {
        let mut reads = vec![];
        for _ in 0..batches {
            reads.push(pace.rows());
            while pace.rows() > fit {
                pace = pace.refused().unwrap();
                reads.push(pace.rows());
            }
            pace = pace.fitted();
        }
        reads
    }

    // The closest test is `an_export_of_items_with_many_linked_items_is_read_in_smaller_batches` in `crates/services/tests/export.rs`: it sees
    // the batches that fitted, and these are about the reads that were refused, which no file shows.
    #[test]
    fn a_number_that_fitted_is_kept_for_four_batches_before_a_larger_one_is_tried() {
        let pace = Pace::up_to(1000);
        assert_eq!(reads(pace, 1000, 6), [1000; 6], "nothing is refused");
        assert_eq!(
            reads(pace, 300, 9),
            [1000, 500, 250, 250, 250, 250, 500, 250, 250, 250, 250, 500, 250],
            "one refused read for every four batches"
        );
    }

    #[test]
    fn the_batches_grow_to_the_largest_number_and_shrink_to_one_row() {
        let small = Pace::up_to(5).refused().unwrap();
        assert_eq!(reads(small, 5, 10), [2, 2, 2, 2, 4, 4, 4, 4, 5, 5]);
        let one = small.refused().unwrap();
        assert_eq!((one.rows(), one.refused()), (1, None));
        // A batch refused after three that fitted: the smaller number has to fit four times of its own.
        let later = Pace::up_to(8).fitted().fitted().fitted().refused().unwrap();
        assert_eq!(reads(later, 8, 5), [4, 4, 4, 4, 8]);
    }
}
