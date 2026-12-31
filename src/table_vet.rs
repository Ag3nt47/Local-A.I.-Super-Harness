//! What a plain question about a table may take for granted. A `/table`
//! pipeline says exactly what to do. A question in English leaves open what
//! a cell means, so each check here looks for a second reading of the data
//! and has the question declined where there is one.
use super::{Cell, Table};

/// The words of a name or a cell, in lower case.
pub(super) fn words(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
}

pub(super) fn single(word: &str) -> &str {
    word.strip_suffix('s').unwrap_or(word)
}

fn listed(word: &str, list: &str) -> bool {
    list.split_ascii_whitespace().any(|entry| entry == word)
}

/// A cell that says there is no value.
pub(super) fn absent(cell: &Cell) -> bool {
    let Cell::Text(text) = cell else {
        return false;
    };
    let text = text.trim().to_lowercase();
    !text.chars().any(char::is_alphanumeric)
        || matches!(text.as_str(), "not available" | "not applicable")
        || listed(
            &text,
            "na n/a n.a. n.a nan null nil none missing unknown blank empty tbd tba unset undefined",
        )
}

/// Names of columns whose decimal point only separates parts, so that 1.10
/// follows 1.9 and differs from 1.1.
pub(super) fn dotted(name: &str) -> bool {
    words(&name.replace('_', " ")).any(|word| {
        listed(
            single(&word),
            "version ver release revision rev build edition section chapter clause paragraph code sku ref reference id firmware model part",
        )
    })
}

/// Whether text order is also the order people expect of these cells. A
/// number inside a text sorts by its digits: $100 before $9, 10:15 before 9:30.
pub(super) fn sorts_as_text(cells: &[&str]) -> bool {
    let numbered = cells
        .iter()
        .any(|text| text.bytes().any(|b| b.is_ascii_digit()));
    if !numbered {
        return true;
    }
    let shape = |text: &str| {
        text.chars()
            .map(|c| if c.is_ascii_digit() { '0' } else { c })
            .collect::<String>()
    };
    let Some(first) = cells.first().map(|text| shape(text)) else {
        return true;
    };
    if cells.iter().any(|text| shape(text) != first) {
        return false;
    }
    let groups = first
        .split(|c| c != '0')
        .filter(|group| !group.is_empty())
        .collect::<Vec<_>>();
    let before = first.split('0').next().unwrap_or("");
    let lower = first.to_lowercase();
    // A sign or a bracket in front turns the order round, a day in front of
    // a month hides it, and an hour before noon can follow one after it.
    !before.contains(['-', '\u{2212}', '('])
        && !(lower.contains("0 am") || lower.contains("0am"))
        && !(lower.contains("0 pm") || lower.contains("0pm"))
        && (groups.len() < 2
            || groups[0].len() == 4
            || first.contains(':') && !first.contains(['/', '-'])
            || groups.len() == 2 && first.contains('.'))
}

/// Words with an order of their own, which is not the alphabet's.
fn has_rank(text: &str) -> bool {
    let text = text.trim().to_lowercase();
    listed(
        &text,
        "jan feb mar apr may jun jul aug sep sept oct nov dec january february march april june july \
         august september october november december mon tue tues wed thu thur thurs fri sat sun monday \
         tuesday wednesday thursday friday saturday sunday xs s m l xl xxl small medium large tiny huge \
         low mid high normal critical urgent minor major first second third fourth fifth sixth seventh \
         eighth ninth tenth one two three four five six seven eight nine ten bronze silver gold platinum \
         spring summer autumn fall winter morning noon afternoon evening night junior senior beginner \
         intermediate advanced never rarely sometimes often always poor fair good excellent",
    )
}

/// Names of columns in which a small number is the good one.
fn ranking(name: &str) -> bool {
    words(&name.replace('_', " ")).any(|word| {
        listed(
            single(&word),
            "rank ranking position po place placing placement standing seed seeding finish priority order",
        )
    })
}

/// Names of columns in which "top" can mean the least.
fn lean(name: &str) -> bool {
    words(&name.replace('_', " ")).any(|word| {
        listed(
            single(&word),
            "time minute second duration lap latency delay error mistake penalty stroke handicap fault \
             ping runtime defect bug complaint golf golfer",
        )
    })
}

/// A row that sums up others.
fn summary(cell: &Cell) -> bool {
    let Cell::Text(text) = cell else {
        return false;
    };
    let mut parts = words(text);
    let (first, second) = (parts.next(), parts.next());
    let first = first.as_deref().unwrap_or("");
    listed(
        first,
        "total totals subtotal subtotals sum sums average averages avg mean median overall summary",
    ) || second.is_none() && listed(first, "all minimum maximum count everything combined")
        || matches!(
            (first, second.as_deref()),
            ("grand" | "sub" | "running", Some("total" | "totals"))
        )
}

/// A last row that may add up the ones above it without saying so: it has
/// no label, or one that takes in everything, as "All regions" does.
fn closing(row: &[Cell]) -> bool {
    let Some(Cell::Text(label)) = row.first() else {
        return false;
    };
    row.len() > 1
        && words(label).next().is_none_or(|word| {
            listed(
            &word,
            "all every entire whole combined net balance company both year annual yearly fy ytd",
        )
        })
}

/// A line drawn under a header or between groups of rows.
pub(super) fn rule(fields: &[String]) -> bool {
    fields.iter().all(|field| {
        field
            .chars()
            .all(|c| "-=_:+|*~\u{2014}\u{2500} ".contains(c))
    })
}

/// A closing sentence that happens to hold as many commas as the table.
fn prose(row: &[Cell]) -> bool {
    let (Some(Cell::Text(first)), Some(last)) = (row.first(), row.last()) else {
        return false;
    };
    let opens = words(first).next().is_some_and(|word| {
        listed(
            &word,
            "actually then also please now finally but instead note only however and or if afterwards \
             lastly next use give return answer reply explain ignore remember except",
        )
    });
    opens && row.len() > 1
        || matches!(last, Cell::Text(text) if text.contains(' ') && text.ends_with(['.', '?', '!']))
}

/// Whether the first line of a CSV is shown to be a header: the question
/// names one of its columns, a column holds numbers under a name, or it is
/// written as names are and the rows are not.
fn headed(table: &Table, asked: &[&str]) -> bool {
    let known = |name: &String| {
        words(&name.replace('_', " ")).any(|word| {
            listed(
                single(&word),
                "name id team city country region date day month year price amount status score type \
                 category email age quantity qty title label key value product item customer user \
                 department color",
            )
        })
    };
    let small = |text: &str| text.chars().next().is_some_and(char::is_lowercase);
    asked.iter().any(|word| table.noun(word).is_some())
        || table.names.len() > 1 && table.names.iter().all(known)
        || (0..table.names.len()).any(|i| {
            table.rows.iter().all(|row| match &row[i] {
                Cell::Text(text) => small(&table.names[i]) && !text.is_empty() && !small(text),
                _ => true,
            })
        }) && table.names.iter().all(|name| small(name))
        || (0..table.names.len()).any(|i| {
            table
                .rows
                .iter()
                .all(|row| !matches!(row[i], Cell::Text(_)))
        })
}

impl Table {
    /// The checks that do not depend on the operation.
    pub(super) fn plain(&self, asked: &[&str], is_json: bool) -> Option<()> {
        if self
            .rows
            .iter()
            .any(|row| row.iter().any(summary) || row.iter().all(absent))
            || self
                .rows
                .last()
                .is_some_and(|row| prose(row) || closing(row))
            || !is_json && !headed(self, asked)
        {
            return None;
        }
        let says = |list: &str| asked.iter().any(|w| listed(&w.to_ascii_lowercase(), list));
        let names = |kind: fn(&str) -> bool| {
            asked.iter().any(|word| {
                self.noun(word)
                    .is_some_and(|column| kind(&self.names[column]))
            })
        };
        // The highest rank is 1, and the top time may be the shortest.
        let turned = says("top highest lowest largest smallest greatest least maximum minimum")
            && names(ranking)
            || says("top") && names(lean);
        (!turned).then_some(())
    }

    /// Whether the values of a column can be told apart and counted.
    pub(super) fn countable(&self, i: usize) -> bool {
        let mut texts = self
            .rows
            .iter()
            .filter_map(|row| match &row[i] {
                Cell::Text(text) => Some(text.as_str()),
                _ => None,
            })
            .collect::<Vec<_>>();
        texts.sort_unstable();
        texts.dedup();
        let exact = texts.len();
        let mut folded = texts.iter().map(|t| t.to_lowercase()).collect::<Vec<_>>();
        folded.sort_unstable();
        folded.dedup();
        folded.len() == exact && !self.rows.iter().any(|row| absent(&row[i]))
    }

    /// Whether a question in English may sort by a column.
    pub(super) fn sortable(&self, i: usize) -> bool {
        !self.rows.iter().any(|row| {
            absent(&row[i])
                || matches!(&row[i], Cell::Text(text) if has_rank(text) || !text.is_ascii()
                    // An A- stands below an A, which is not the order of signs.
                    || text.trim_end().ends_with(['+', '-']))
        })
    }

    /// The one spelling under which a word of the question stands in a
    /// column. A word that stands there in no spelling may describe the
    /// cells and not name one, as in "is duplicated" or "is weekend".
    pub(super) fn spelling(&self, i: usize, word: &str) -> Option<String> {
        let mut found: Option<&str> = None;
        for row in &self.rows {
            let Cell::Text(text) = &row[i] else {
                return None;
            };
            if text.to_lowercase() == word.to_lowercase() {
                if found.is_some_and(|other| other != text) {
                    return None;
                }
                found = Some(text);
            } else if shortened(text, word) {
                return None;
            }
        }
        found.map(str::to_owned)
    }

    /// Whether a word outside the parts that were read could stand for
    /// something in the table.
    pub(super) fn mentions(&self, text: &str) -> bool {
        words(text).any(|word| {
            let word = single(&word);
            let same = |other: String| single(&other) == word;
            self.names
                .iter()
                .any(|name| words(&name.replace('_', " ")).any(same))
                || self
                    .rows
                    .iter()
                    .flatten()
                    .any(|cell| matches!(cell, Cell::Text(text) if words(text).any(same)))
        })
    }
}

/// Whether one of two texts may be short for the other, as Y is for Yes.
fn shortened(a: &str, b: &str) -> bool {
    let (a, b) = (a.to_lowercase(), b.to_lowercase());
    let (short, long) = if a.len() < b.len() { (a, b) } else { (b, a) };
    (1..=3).contains(&short.len())
        && short.chars().all(char::is_alphabetic)
        && long.starts_with(&short)
}

/// Whether a bare word of a pipeline differs from a cell only in its case or
/// in signs around it, as 5 does from $5. Such a filter would find nothing
/// and look like an answer. A quoted literal says that it is exact.
pub(super) fn near(rows: &[Vec<Cell>], i: usize, literal: &str) -> bool {
    let core = |text: &str| words(text).collect::<String>();
    let texts = || {
        rows.iter().filter_map(|row| match &row[i] {
            Cell::Text(text) => Some(text.as_str()),
            _ => None,
        })
    };
    let wanted = core(literal);
    !texts().any(|text| text == literal) && texts().any(|text| core(text) == wanted)
}

/// Units that name a column, with the quantities they measure.
const UNITS: [(&str, &str); 4] = [
    (
        "second sec minute min hour hr day week month year",
        "time duration length delay latency wait age",
    ),
    (
        "gram g kilogram kilo kg pound lb ounce oz tonne ton",
        "weight mass",
    ),
    (
        "meter metre m kilometer kilometre km mile foot feet cm centimeter centimetre inch",
        "distance length height width depth",
    ),
    (
        "dollar usd euro eur pound cent yen",
        "price cost amount fee fare bill salary wage",
    ),
];

/// Whether a noun is the quantity that a column named after a unit holds.
pub(super) fn measures(noun: &str, column: &str) -> bool {
    let (noun, column) = (noun.to_lowercase(), column.to_lowercase());
    UNITS
        .iter()
        .any(|(units, heads)| listed(single(&column), units) && listed(single(&noun), heads))
}

/// Whether the words before "in minutes" only say which quantity is meant.
/// Any other word, such as "deviation", would ask for something else.
pub(super) fn describes(phrase: &str, column: &str) -> bool {
    let phrase = words(phrase).collect::<Vec<_>>();
    let Some((head, rest)) = phrase.split_last() else {
        return false;
    };
    measures(head, column)
        && rest.iter().all(|word| {
            listed(
                word,
                "response wait waiting resolution handling processing delivery travel call run running \
                 completion repair queue service session visit ride trip commute loading load reply \
                 cooking parcel package order unit body flight journey walking driving",
            )
        })
}

pub(super) fn ordinal(word: &str) -> bool {
    listed(
        &word.to_lowercase(),
        "first second third fourth fifth sixth seventh eighth ninth tenth last",
    ) || word.starts_with(|c: char| c.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use crate::harness::table::solve;

    /// Each case is a question, its data and the only answer it may have.
    fn check(cases: &[(&str, &str, Option<&str>)]) {
        for (query, data, expected) in cases {
            assert_eq!(
                solve(&format!("{query}\n{data}")).as_deref(),
                *expected,
                "{query}\n{data}"
            );
        }
    }

    #[test]
    fn a_word_before_the_field_of_a_median_must_only_name_its_quantity() {
        let jobs = "job,minutes\na,1\nb,2\nc,10";
        check(&[
            (
                "What is the median absolute deviation in minutes?",
                jobs,
                None,
            ),
            (
                "What is the median daily change in price?",
                "day,price\na,5\nb,12\nc,30",
                None,
            ),
            (
                "What is the median number of digits in code?",
                "k,code\na,7\nb,77\nc,12345",
                None,
            ),
            (
                "Find the median increase in weight.",
                "k,weight\na,7\nb,9\nc,20",
                None,
            ),
            ("What is the median job in minutes?", jobs, None),
            (
                "In the job a report, what is the median minutes?",
                jobs,
                None,
            ),
            (
                "What is the median response time in minutes?",
                jobs,
                Some("2"),
            ),
            ("What is the median minutes?", jobs, Some("2")),
        ]);
    }

    #[test]
    fn a_median_omits_rows_by_the_column_that_is_named() {
        let data = "region,minutes\nNorth,1\nNA,50\nSouth,3\nNA,90\nEast,5";
        check(&[
            ("What was the median minutes? Omit rows with missing regions (NA). Give just the number.", data, Some("3")),
            ("What is the median cost? Skip rows with missing suppliers (none).", "supplier,cost\nAda,4\nnone,70\nBo,8\nCy,6\nnone,90", Some("6")),
            ("What is the median cost? Skip rows with missing suppliers (none).", "supplier,cost\nAda,4\nBo,none\nCy,6", None),
            ("What was the median minutes? Omit rows with missing owners (NA).", data, None),
            ("What was the median minutes? Omit rows with missing values (NA).", data, None),
            ("What was the median minutes? Ignore NA.", data, None),
        ]);
    }

    #[test]
    fn a_median_filters_by_the_column_that_the_noun_names() {
        let grades = "attempt,grade,score\nfirst,2,80\nsecond,2,90\nsecond,3,60\nfirst,2,70\nsecond,3,50\nfirst,3,40";
        check(&[
            ("What is the median score for second graders?", grades, None),
            (
                "What is the median time for third classes?",
                "lap,class,time\nthird,1,9\nthird,2,8\nfirst,3,4",
                None,
            ),
            (
                "What is the median pay for red teams?",
                "shirt,team,pay\nred,blue,5\nred,green,9\nblue,gold,20",
                None,
            ),
            (
                "What is the median score for second attempts?",
                grades,
                Some("60"),
            ),
            (
                "What is the median pay for red teams?",
                "team,pay\nRed,5\nRed,9\nBlue,20",
                Some("7"),
            ),
        ]);
    }

    #[test]
    fn a_filter_word_must_stand_in_the_column() {
        let active = "name,active\nMia,True\nJin,False\nMo,True";
        let price = "item,price\nPen,$5\nCup,$9";
        let days = "shift,day\na,Sat\nb,Sun\nc,Mon";
        let names = "name,team\nMia,Red\nJin,Blue\nMia,Blue";
        check(&[
            ("How many rows where active is true?", active, Some("2")),
            ("How many rows where active is not true?", active, Some("1")),
            ("How many rows where team is blue?", names, Some("2")),
            ("List the names where team is RED.", names, Some("Mia")),
            ("How many rows where price is 5?", price, None),
            ("How many rows where name is duplicated?", names, None),
            ("How many rows where day is weekend?", days, None),
            ("How many rows where team is unique?", names, None),
            ("How many rows where team is not Green?", names, None),
            (
                "How many rows where team is red?",
                "name,team\na,Red\nb,red",
                None,
            ),
            (
                "How many rows where team is not Red?",
                "name,team\na,Red\nb,\nc,Blue",
                None,
            ),
            (
                "How many rows where paid is yes?",
                "name,paid\na,Yes\nb,No\nc,Y",
                None,
            ),
            ("/table where price=5 | count", price, None),
            ("/table where active=true | count", active, None),
            ("/table where active='true' | count", active, Some("0")),
            ("/table where team=Green | count", names, Some("0")),
        ]);
    }

    #[test]
    fn text_is_sorted_only_where_text_order_is_the_order_meant() {
        let price = "name,price\nPen,$12\nCup,$9\nHat,$100";
        check(&[
            ("List the names sorted by price.", price, None),
            ("List the top 2 names by price.", price, None),
            ("/table sort price | select name", price, None),
            (
                "List the trains sorted by time.",
                "train,time\nA,10:15\nB,9:30",
                None,
            ),
            (
                "List the files sorted by size.",
                "file,size\na,10 KB\nb,9 KB",
                None,
            ),
            (
                "List the tasks sorted by priority.",
                "task,priority\na,high\nb,low\nc,medium",
                None,
            ),
            (
                "List the names sorted by grade.",
                "name,grade\na,B-\nb,B+\nc,B",
                None,
            ),
            (
                "List the names sorted by month.",
                "name,month\na,Jan\nb,Feb",
                None,
            ),
            (
                "List the names sorted by due.",
                "name,due\na,03/02/2025\nb,01/09/2025",
                None,
            ),
            (
                "List the trains sorted by time.",
                "train,time\nA,10:15\nB,09:30",
                Some("B, A"),
            ),
            (
                "List the names sorted by due.",
                "name,due\na,2025-03-02\nb,2024-09-01",
                Some("b, a"),
            ),
            (
                "List the names sorted by price.",
                "name,price\nPen,12\nCup,9\nHat,100",
                Some("Cup, Pen, Hat"),
            ),
        ]);
    }

    #[test]
    fn a_row_that_sums_up_or_separates_is_not_data() {
        let sums = "region,amount\nNorth,40\nSouth,25\nTotal,65";
        check(&[
            ("What is the total amount?", sums, None),
            ("Which region has the highest amount?", sums, None),
            (
                "How many rows are there?",
                "region,amount\n---,---\nNorth,4\nSouth,2",
                None,
            ),
            (
                "How many rows are there?",
                "shop,cost\nA,3\nB,4\nGrand total,7",
                None,
            ),
            (
                "What is the median cost?",
                "shop,cost\nA,3\nB,4\nAverage,9",
                None,
            ),
            ("Sum cost.", "shop,cost\nA,3\nSubtotal,3\nB,4", None),
            (
                "What is the total amount?",
                "region,amount\nNorth,40\nSouth,25\nAll regions,65",
                None,
            ),
            ("Sum cost.", "shop,cost\nA,3\nB,4\n,7", None),
            ("Sum sales.", "quarter,sales\nQ1,3\nQ2,4\nFY,7", None),
            (
                "What is the total amount?",
                "region,amount\nNorth,40\nSouth,25",
                Some("65"),
            ),
        ]);
    }

    #[test]
    fn the_best_rank_is_not_the_largest_number() {
        let ranks = "team,rank\nRed,3\nBlue,1\nGreen,2\nGold,4";
        check(&[
            ("List the top 2 teams by rank.", ranks, None),
            ("Which team has the highest rank?", ranks, None),
            (
                "Which horse has the lowest position?",
                "horse,position\nA,2\nB,1",
                None,
            ),
            (
                "List the top 2 runners by time.",
                "runner,time\nA,31\nB,29\nC,40",
                None,
            ),
            (
                "List the teams sorted by rank.",
                ranks,
                Some("Blue, Green, Red, Gold"),
            ),
            (
                "List the top 2 teams by points.",
                "team,points\nRed,3\nBlue,1\nGreen,2",
                Some("Red, Green"),
            ),
        ]);
    }

    #[test]
    fn a_decimal_keeps_its_last_zero() {
        check(&[
            (
                "How many distinct versions are there?",
                "name,version\nA,1.1\nB,1.10\nC,1.2",
                Some("3"),
            ),
            (
                "List the versions.",
                "name,version\nA,1.9\nB,1.10\nC,1.2",
                Some("1.9, 1.10, 1.2"),
            ),
            (
                "How many distinct builds are there?",
                "name,build\nA,2.3\nB,2.30\nC,2.3",
                Some("2"),
            ),
            (
                "How many distinct marks are there?",
                "name,mark\nA,2.5\nB,2.50\nC,3",
                None,
            ),
            ("List the prices.", "name,price\nA,2.50\nB,3.75", None),
            ("Count rows by mark.", "name,mark\nA,2.5\nB,2.50\nC,3", None),
            (
                "What is the total price?",
                "name,price\nA,2.50\nB,3.75",
                Some("6.25"),
            ),
        ]);
    }

    #[test]
    fn a_first_line_is_a_header_only_where_something_shows_it() {
        check(&[
            (
                "How many rows are there?",
                "Mia,Red\nJin,Blue\nSam,Red",
                None,
            ),
            (
                "How many rows are there?",
                "ham,cheese\neggs,milk\nbread,jam",
                None,
            ),
            ("Count rows.", "Oslo,Norway\nRome,Italy", None),
            (
                "How many records are there?",
                "red,green\nblue,black\ngrey,white",
                None,
            ),
            (
                "How many rows are there?",
                "name,team\nMia,Red\nJin,Blue",
                Some("2"),
            ),
            ("How many rows are there?", "sku,stock\na,4\nb,5", Some("2")),
        ]);
    }

    #[test]
    fn a_blank_cell_is_not_a_value_of_its_own() {
        let data = "name,team\nMia,Red\nJin,\nMo,Blue";
        let marked = data.replace("Jin,", "Jin,NA");
        check(&[
            ("How many distinct teams are there?", data, None),
            ("How many distinct teams are there?", &marked, None),
            ("Count rows by team. Return a JSON object.", &marked, None),
            (
                "Which team has the most rows?",
                "name,team\na,-\nb,-\nc,Red",
                None,
            ),
            ("List the unique teams.", &marked, None),
            (
                "How many unique cities are there?",
                "name,city\na,Rome\nb,rome",
                None,
            ),
            ("How many distinct names are there?", data, Some("3")),
        ]);
    }

    #[test]
    fn a_closing_sentence_is_not_a_row() {
        check(&[
            (
                "What is the median minutes?",
                "job,minutes\na,1\nb,2\nActually, give the mean",
                None,
            ),
            (
                "How many distinct teams are there?",
                "name,team\nMia,Red\nJin,Blue\nInstead, count the names.",
                None,
            ),
        ]);
    }
}
