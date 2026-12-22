//! Les périodes des quêtes : la journée et la semaine (du lundi) de Paris.

use jiff::{Timestamp, ToSpan as _, civil::Date};

use crate::clock;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    Day,
    Week,
}

impl Scope {
    pub fn key(self) -> &'static str {
        match self {
            Self::Day => "day",
            Self::Week => "week",
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Day => "Quêtes du jour",
            Self::Week => "Quêtes de la semaine",
        }
    }
}

/// Une journée ou une semaine (du lundi) de Paris, [début, fin[.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Period {
    pub scope: Scope,
    first: Date,
    pub start: Timestamp,
    pub end: Timestamp,
}

impl Period {
    fn starting(scope: Scope, first: Date) -> Self {
        let last = match scope {
            Scope::Day => first,
            Scope::Week => first.saturating_add(6.days()),
        };
        // Midi existe toujours, et tombe le bon jour quel que soit le changement d'heure.
        let noon = |day: Date| {
            clock::paris()
                .to_timestamp(day.at(12, 0, 0, 0))
                .expect("Paris noon exists and stays in range")
        };
        Self {
            scope,
            first,
            start: clock::paris_midnight(noon(first)),
            end: clock::next_paris_midnight(noon(last)),
        }
    }

    /// La période en cours à `at`.
    pub fn at(scope: Scope, at: Timestamp) -> Self {
        let today = clock::paris_date(at);
        let first = match scope {
            Scope::Day => today,
            Scope::Week => {
                today.saturating_sub(i64::from(today.weekday().to_monday_zero_offset()).days())
            }
        };
        Self::starting(scope, first)
    }

    /// La période d'avant : ses récompenses se réclament encore, une quête finie à 23 h 59 n'est pas
    /// perdue.
    #[must_use]
    pub fn previous(self) -> Self {
        let back = match self.scope {
            Scope::Day => 1,
            Scope::Week => 7,
        };
        Self::starting(self.scope, self.first.saturating_sub(back.days()))
    }

    /// Son premier jour, qui la désigne en base.
    pub fn key(self) -> String {
        self.first.to_string()
    }

    /// Les jours qu'elle couvre.
    pub fn days(self) -> impl Iterator<Item = Self> {
        let count = match self.scope {
            Scope::Day => 1,
            Scope::Week => 7,
        };
        (0..count)
            .map(move |n: i64| Self::starting(Scope::Day, self.first.saturating_add(n.days())))
    }
}
