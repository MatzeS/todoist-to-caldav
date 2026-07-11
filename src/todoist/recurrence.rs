use std::str::FromStr;

use anyhow::bail;
use chrono::{NaiveTime, Timelike};
use icalendar::UnvalidatedRRule;
use thiserror::Error;

#[derive(Error, Debug)]
pub enum ParsingError {
    #[error("Invalid format for `{0}`: {1}")]
    InvalidFormat(String, String),

    #[error("Invalid input `{0}`: {1}")]
    InvalidValue(String, String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ordinal {
    num: u8,
}

impl FromStr for Ordinal {
    type Err = ParsingError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        if input.contains(" ") || input.trim().len() != input.len() {
            return Err(ParsingError::InvalidFormat(
                input.to_string(),
                "Spaces in ordinal".to_string(),
            ));
        }

        let input = input
            .replace("1st", "1")
            .replace("2nd", "2")
            .replace("3rd", "3")
            .replace("th", "");

        let input = input.parse::<u8>().map_err(|_| {
            ParsingError::InvalidFormat(input.to_string(), "Cannot be parsed as u8".to_string())
        })?;

        if input == 0 {
            return Err(ParsingError::InvalidValue(
                input.to_string(),
                "Ordinal cannot be null".to_string(),
            ));
        }

        Ok(Ordinal { num: input })
    }
}

impl Ordinal {
    pub fn as_month_day(&self) -> i8 {
        self.num.try_into().expect("Unexpected ordinal overflow")
    }

    pub fn get_num(&self) -> u8 {
        self.num
    }

    pub fn as_interval(&self) -> u16 {
        self.get_num().into()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Token {
    Other,
    Ordinal(Ordinal),

    Weekday(chrono::Weekday),
    Month(chrono::Month),

    Workday,

    Days,
    Weeks,
    Years,
    Months,

    Time(NaiveTime),

    Last,
    Of,

    At,
}

impl Token {
    pub fn is_time(&self) -> bool {
        matches!(self, Token::Time(_))
    }
}

impl FromStr for Token {
    type Err = ParsingError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        if let Ok(weekday) = chrono::Weekday::from_str(input) {
            return Ok(Token::Weekday(weekday));
        }

        if let Ok(month) = chrono::Month::from_str(input) {
            return Ok(Token::Month(month));
        }

        if let Ok(ordinal) = Ordinal::from_str(input) {
            return Ok(Token::Ordinal(ordinal));
        }

        if let Ok(time) = NaiveTime::parse_from_str(input, "%H:%M") {
            return Ok(Token::Time(time));
        }

        match input {
            "other" => return Ok(Token::Other),
            "workday" => return Ok(Token::Workday),
            "day" | "days" => return Ok(Token::Days),
            "week" | "weeks" => return Ok(Token::Weeks),
            "month" | "months" => return Ok(Token::Months),
            "year" | "years" => return Ok(Token::Years),
            "at" => return Ok(Token::At),
            "last" => return Ok(Token::Last),
            "of" => return Ok(Token::Of),
            _ => {}
        };

        Err(ParsingError::InvalidFormat(
            input.to_string(),
            "Unrecognized token".to_string(),
        ))
    }
}

pub struct Recurrence {
    tokens: Vec<Token>,
}

impl FromStr for Recurrence {
    type Err = ParsingError;

    fn from_str(input: &str) -> Result<Self, Self::Err> {
        let input = input.to_lowercase();

        let Some(input) = input.strip_prefix("every ") else {
            return Err(ParsingError::InvalidFormat(
                input.to_string(),
                "Recurrence string does not start with 'every '".to_string(),
            ));
        };
        let mut input = input.to_string();

        // expand all words
        input.push(' ');
        #[allow(clippy::no_effect_replace)]
        let input = input
            // Replace with suffix space to avoid partial word matches like
            // 'mon' in 'monday' and 'month'.
            .replace("mon ", "monday ")
            .replace("tue ", "thursday ")
            .replace("wed ", "wednesday ")
            .replace("thur ", "thursday ")
            .replace("fri ", "friday ")
            .replace("sat ", "saturday ")
            .replace("sun ", "sunday ")
            .replace("jan ", "january ")
            .replace("feb ", "february ")
            .replace("mar ", "march ")
            .replace("apr ", "april ")
            .replace("may ", "may ")
            .replace("jun ", "june ")
            .replace("jul ", "july ")
            .replace("aug ", "august ")
            .replace("sep ", "september ")
            .replace("oct ", "october ")
            .replace("nov ", "november ")
            .replace("dec ", "december ");

        // Saftey: Added above for word replacement
        let input = input.strip_suffix(" ").unwrap();

        let tokens: Vec<_> = input.split(" ").collect();
        let mut parsed_tokens = Vec::with_capacity(tokens.len());

        for t in tokens {
            parsed_tokens.push(Token::from_str(t)?);
        }

        Ok(Self {
            tokens: parsed_tokens,
        })
    }
}

impl TryFrom<Recurrence> for UnvalidatedRRule {
    type Error = anyhow::Error;

    fn try_from(input: Recurrence) -> Result<Self, Self::Error> {
        let mut tokens: Vec<_> = input
            .tokens
            .into_iter()
            .filter(|e| *e != Token::At)
            .collect();

        let time = tokens.pop_if(|e| e.is_time());

        use Token::*;
        let mut rrule = match tokens.as_slice() {
            // "every 1st"
            [Ordinal(o)] => UnvalidatedRRule::new(rrule::Frequency::Monthly)
                .by_month_day(vec![o.as_month_day()]),

            [Weekday(w)] => UnvalidatedRRule::new(rrule::Frequency::Weekly)
                .by_weekday(vec![rrule::NWeekday::Every(*w)]),

            // every 4 jan (parsed as 4th january)
            [Ordinal(day), Month(m)] => UnvalidatedRRule::new(rrule::Frequency::Yearly)
                .by_month(&[*m])
                .by_month_day(vec![day.as_month_day()]),
            [Month(m), Ordinal(day)] => UnvalidatedRRule::new(rrule::Frequency::Yearly)
                .by_month(&[*m])
                .by_month_day(vec![day.as_month_day()]),

            [Ordinal(o), Weekday(w)] => UnvalidatedRRule::new(rrule::Frequency::Monthly)
                .by_weekday(vec![rrule::NWeekday::Nth(o.get_num().into(), *w)]),

            [Ordinal(o), Weekday(w), Month(m)] => UnvalidatedRRule::new(rrule::Frequency::Yearly)
                .by_month(&[*m])
                .by_weekday(vec![rrule::NWeekday::Nth(o.get_num().into(), *w)]),

            [Other, Days] => UnvalidatedRRule::new(rrule::Frequency::Daily).interval(2),

            [Other, Weekday(w)] => UnvalidatedRRule::new(rrule::Frequency::Weekly)
                .by_weekday(vec![rrule::NWeekday::Every(*w)])
                .interval(2),

            [Years] => UnvalidatedRRule::new(rrule::Frequency::Yearly),
            [Months] => UnvalidatedRRule::new(rrule::Frequency::Monthly),
            [Weeks] => UnvalidatedRRule::new(rrule::Frequency::Weekly),
            [Days] => UnvalidatedRRule::new(rrule::Frequency::Daily),
            [Ordinal(o), Years] => {
                UnvalidatedRRule::new(rrule::Frequency::Yearly).interval(o.as_interval())
            }
            [Ordinal(o), Months] => {
                UnvalidatedRRule::new(rrule::Frequency::Monthly).interval(o.as_interval())
            }
            [Ordinal(o), Weeks] => {
                UnvalidatedRRule::new(rrule::Frequency::Weekly).interval(o.as_interval())
            }
            [Ordinal(o), Days] => {
                UnvalidatedRRule::new(rrule::Frequency::Daily).interval(o.as_interval())
            }

            [Workday] => UnvalidatedRRule::new(rrule::Frequency::Weekly).by_weekday(vec![
                rrule::NWeekday::Every(rrule::Weekday::Mon),
                rrule::NWeekday::Every(rrule::Weekday::Tue),
                rrule::NWeekday::Every(rrule::Weekday::Wed),
                rrule::NWeekday::Every(rrule::Weekday::Thu),
                rrule::NWeekday::Every(rrule::Weekday::Fri),
            ]),

            [Last, Weekday(w), Of, Month(m)] => UnvalidatedRRule::new(rrule::Frequency::Yearly)
                .by_month(&[*m])
                .by_weekday(vec![rrule::NWeekday::Nth(-1, *w)]),

            _ => {
                bail!("unhandled token sequence: {:#?}", tokens)
            }
        };

        if let Some(Time(time)) = time {
            rrule = rrule
                .by_hour(vec![time.hour() as u8])
                .by_minute(vec![time.minute() as u8]);
        }

        Ok(rrule)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    pub fn test_parse_ordinal() {
        assert_eq!("1st".parse::<Ordinal>().unwrap().num, 1);
        assert_eq!("2nd".parse::<Ordinal>().unwrap().num, 2);
        assert_eq!("3rd".parse::<Ordinal>().unwrap().num, 3);
        assert_eq!("4th".parse::<Ordinal>().unwrap().num, 4);
        assert_eq!("5".parse::<Ordinal>().unwrap().num, 5);
        assert_eq!("13".parse::<Ordinal>().unwrap().num, 13);
        assert_eq!("21st".parse::<Ordinal>().unwrap().num, 21);
        assert_eq!("21".parse::<Ordinal>().unwrap().num, 21);
        // technically not correct, but well..
        assert_eq!("11th".parse::<Ordinal>().unwrap().num, 11);

        assert!("1nd".parse::<Ordinal>().is_err());
        assert!("2st".parse::<Ordinal>().is_err());
        assert!("3nd".parse::<Ordinal>().is_err());
        assert!("5st".parse::<Ordinal>().is_err());
    }

    #[test]
    pub fn test_recurrence_to_rrule() {
        macro_rules! assert_conversion {
            ($input:expr, $output:expr) => {
                let recurrence: Recurrence = $input.parse().unwrap();
                let rrule: UnvalidatedRRule = recurrence.try_into().unwrap();
                assert_eq!(rrule.to_string(), $output);
            };
        }

        assert_conversion!("every day 20:00", "FREQ=DAILY;BYHOUR=20;BYMINUTE=0");
        assert_conversion!(
            "every other day 23:00",
            "FREQ=DAILY;INTERVAL=2;BYHOUR=23;BYMINUTE=0"
        );
        assert_conversion!(
            "every 3 days 20:00",
            "FREQ=DAILY;INTERVAL=3;BYHOUR=20;BYMINUTE=0"
        );
        assert_conversion!(
            "every other day 23:00",
            "FREQ=DAILY;INTERVAL=2;BYHOUR=23;BYMINUTE=0"
        );
        assert_conversion!("every 60 days", "FREQ=DAILY;INTERVAL=60");
        assert_conversion!("every 7 days", "FREQ=DAILY;INTERVAL=7");
        assert_conversion!(
            "every 4 days 20:00",
            "FREQ=DAILY;INTERVAL=4;BYHOUR=20;BYMINUTE=0"
        );
        assert_conversion!(
            "every other day 20:00",
            "FREQ=DAILY;INTERVAL=2;BYHOUR=20;BYMINUTE=0"
        );
        assert_conversion!("every tue", "FREQ=WEEKLY;BYDAY=TH");
        assert_conversion!(
            "every sun at 10:00",
            "FREQ=WEEKLY;BYHOUR=10;BYMINUTE=0;BYDAY=SU"
        );
        assert_conversion!("every 16 weeks", "FREQ=WEEKLY;INTERVAL=16");
        assert_conversion!("every 1 week at 12:00", "FREQ=WEEKLY;BYHOUR=12;BYMINUTE=0");
        assert_conversion!("every sat", "FREQ=WEEKLY;BYDAY=SA");
        assert_conversion!(
            "every thur at 10:00",
            "FREQ=WEEKLY;BYHOUR=10;BYMINUTE=0;BYDAY=TH"
        );
        assert_conversion!(
            "every wed at 14:00",
            "FREQ=WEEKLY;BYHOUR=14;BYMINUTE=0;BYDAY=WE"
        );
        assert_conversion!("every week 20:00", "FREQ=WEEKLY;BYHOUR=20;BYMINUTE=0");
        assert_conversion!("every 2 weeks", "FREQ=WEEKLY;INTERVAL=2");
        assert_conversion!(
            "every workday 10:00",
            "FREQ=WEEKLY;BYHOUR=10;BYMINUTE=0;BYDAY=MO,TU,WE,TH,FR"
        );
        assert_conversion!(
            "every other sat at 10:00",
            "FREQ=WEEKLY;INTERVAL=2;BYHOUR=10;BYMINUTE=0;BYDAY=SA"
        );
        assert_conversion!(
            "every sat at 10:00",
            "FREQ=WEEKLY;BYHOUR=10;BYMINUTE=0;BYDAY=SA"
        );
        assert_conversion!("every 1st", "FREQ=MONTHLY;BYMONTHDAY=1");
        assert_conversion!("every 10th", "FREQ=MONTHLY;BYMONTHDAY=10");
        assert_conversion!("every 1st sat", "FREQ=MONTHLY;BYDAY=SA");
        assert_conversion!("every 2nd saturday", "FREQ=MONTHLY;BYDAY=2SA");
        assert_conversion!(
            "every 2nd sat at 12:00",
            "FREQ=MONTHLY;BYHOUR=12;BYMINUTE=0;BYDAY=2SA"
        );
        assert_conversion!("every 3 months", "FREQ=MONTHLY;INTERVAL=3");
        assert_conversion!("every 2nd month", "FREQ=MONTHLY;INTERVAL=2");
        assert_conversion!("every 12 months", "FREQ=MONTHLY;INTERVAL=12");
        assert_conversion!("every 1st sat", "FREQ=MONTHLY;BYDAY=SA");
        assert_conversion!("every 6 months", "FREQ=MONTHLY;INTERVAL=6");
        assert_conversion!(
            "every 1st 10:00",
            "FREQ=MONTHLY;BYMONTHDAY=1;BYHOUR=10;BYMINUTE=0"
        );
        assert_conversion!("every year", "FREQ=YEARLY");
        assert_conversion!("every 1st jan", "FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1");
        assert_conversion!("every 1 jan", "FREQ=YEARLY;BYMONTH=1;BYMONTHDAY=1");
        assert_conversion!("every 1st aug", "FREQ=YEARLY;BYMONTH=8;BYMONTHDAY=1");
        assert_conversion!("every 1st april", "FREQ=YEARLY;BYMONTH=4;BYMONTHDAY=1");
        assert_conversion!("every 1 sat apr", "FREQ=YEARLY;BYMONTH=4;BYDAY=SA");
        assert_conversion!("every 10 Feb", "FREQ=YEARLY;BYMONTH=2;BYMONTHDAY=10");
        assert_conversion!("every 20th march", "FREQ=YEARLY;BYMONTH=3;BYMONTHDAY=20");
        assert_conversion!("every Sep 22th", "FREQ=YEARLY;BYMONTH=9;BYMONTHDAY=22");
        assert_conversion!(
            "every last sunday of march",
            "FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU"
        );
    }
}
