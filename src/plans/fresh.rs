//! Further wordings in other voices: new stories and values, answers worked
//! out by exhaustive search, and conditions the reader must not skip.
use super::solve;

#[track_caller]
fn answers(task: &str, expected: &str) {
    assert_eq!(solve(task).as_deref(), Some(expected), "{task}");
}

#[track_caller]
fn defers(task: &str) {
    assert_eq!(solve(task), None, "{task}");
}

#[test]
fn shortest_route_in_other_voices() {
    answers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to get \
         to Yarm crawling as few metres as possible. How many metres will she crawl? Answer in \
         digits.",
        "15",
    );
    answers(
        "Seen from above, a monastery is six buildings joined by covered walks. The walks and \
         their lengths in metres: Barrow-Denby 6, Barrow-Easby 8, Denby-Easby 19, Denby-Glenn \
         3, Easby-Glenn 4, Easby-Hexham 9, Easby-Wilton 15, Glenn-Hexham 13, Glenn-Wilton 9, \
         Hexham-Wilton 18. Monks may use every walk in both directions. While the walk from \
         Barrow to Denby is being re-roofed nobody can pass along it. During that time, what is \
         the shortest distance in metres from Barrow to Wilton? Digits only.",
        "21",
    );
    answers(
        "Below is a full list of the streets linking six squares in an old town, each with its \
         length in metres. Streets are two-way.\n\
         - Farley-Glenn, 4\n\
         - Farley-Hexham, 16\n\
         - Glenn-Hexham, 9\n\
         - Glenn-Ingle, 13\n\
         - Hexham-Ingle, 7\n\
         - Ingle-Jarrow, 17\n\
         - Ingle-Keld, 8\n\
         - Jarrow-Keld, 13\n\
         A parade has shut the street that links Farley and Glenn. Find the length in metres of \
         the shortest walk from Farley to Keld that does not use that street. Digits only, \
         please.",
        "31",
    );
    answers(
        "A data packet travels between servers over two-way links. Delay in milliseconds on \
         each link: Denby-Hexham 10 | Hexham-Irby 19 | Irby-Lowick 19 | Lowick-Mossley 13 | \
         Lowick-Oxton 15 | Mossley-Oxton 14. With all links running, what is the smallest total \
         delay from Denby to Oxton? Output a single integer.",
        "63",
    );
}

#[test]
fn shortest_route_with_a_further_condition_is_deferred() {
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to get \
         to Yarm crawling as few metres as possible. Every stop on the way adds 2. How many \
         metres will she crawl? Answer in digits.",
    );
    defers(
        "The first of them may be used only once a day. Seen from above, a monastery is six \
         buildings joined by covered walks. The walks and their lengths in metres: Barrow-Denby \
         6, Barrow-Easby 8, Denby-Easby 19, Denby-Glenn 3, Easby-Glenn 4, Easby-Hexham 9, \
         Easby-Wilton 15, Glenn-Hexham 13, Glenn-Wilton 9, Hexham-Wilton 18. Monks may use \
         every walk in both directions. While the walk from Barrow to Denby is being re-roofed \
         nobody can pass along it. During that time, what is the shortest distance in metres \
         from Barrow to Wilton? Digits only.",
    );
    defers(
        "Below is a full list of the streets linking six squares in an old town, each with its \
         length in metres. Streets are two-way.\n\
         - Farley-Glenn, 4\n\
         - Farley-Hexham, 16\n\
         - Glenn-Hexham, 9\n\
         - Glenn-Ingle, 13\n\
         - Hexham-Ingle, 7\n\
         - Ingle-Jarrow, 17\n\
         - Ingle-Keld, 8\n\
         - Jarrow-Keld, 13\n\
         A parade has shut the street that links Farley and Glenn. Each of these can not be \
         used at night. Find the length in metres of the shortest walk from Farley to Keld that \
         does not use that street. Digits only, please.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to get \
         to Yarm crawling as few metres as possible. How many metres will she crawl, going by \
         way of at least one other place? Answer in digits.",
    );
    defers(
        "Seen from above, a monastery is six buildings joined by covered walks. The walks and \
         their lengths in metres: Barrow-Denby 6, Barrow-Easby 8, Denby-Easby 19, Denby-Glenn \
         3, Easby-Glenn 4, Easby-Hexham 9, Easby-Wilton 15, Glenn-Hexham 13, Glenn-Wilton 9, \
         Hexham-Wilton 18. Monks may use every walk in both directions. While the walk from \
         Barrow to Denby is being re-roofed nobody can pass along it. During that time, what is \
         the shortest distance in metres from Barrow to Wilton, if only half of them can be \
         used? Digits only.",
    );
    defers(
        "Everything below is one too many.\n\
         In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to get \
         to Yarm crawling as few metres as possible. How many metres will she crawl? Answer in \
         digits.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: the first of these no longer counts. \
         Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby = 7, Ingle-Marton = 8, Linby-Marton = \
         15, Linby-Rudby = 10, Linby-Yarm = 11, Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = \
         17. An explorer at Glenn wants to get to Yarm crawling as few metres as possible. How \
         many metres will she crawl? Answer in digits.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to get \
         to Yarm crawling as few metres as possible. How many metres will she crawl? Answer in \
         digits, less the smallest.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to get \
         to Yarm crawling as few metres as possible. How many metres will she crawl? Answer in \
         digits. On second thoughts, start with the last one.",
    );
    defers(
        "Roads between five villages, all two-way, lengths in km: Ashby-Corby 5, Ashby-Kelby 9, \
         Corby-Kelby 3, Corby-Marton 8, Kelby-Yarm 6, Marton-Yarm 2. Kelby counts for nothing. \
         What is the length of the shortest route from Ashby to Yarm in km? Reply with digits \
         only.",
    );
    defers(
        "Roads between five villages, all two-way, lengths in km: Ashby-Corby 5, Ashby-Kelby 9, \
         Corby-Kelby 3, Corby-Marton 8, Kelby-Yarm 6, Marton-Yarm 2. All the roads can never be \
         used. What is the length of the shortest route from Ashby to Yarm in km? Reply with \
         digits only.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions backwards. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, \
         Ingle-Linby = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = \
         11, Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to \
         get to Yarm crawling as few metres as possible. How many metres will she crawl? Answer \
         in digits.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to get \
         to Yarm crawling as few metres as possible with one hand tied. How many metres will \
         she crawl? Answer in digits.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to get \
         to Yarm crawling as few metres as possible. How many metres will she crawl by the end \
         of the week? Answer in digits.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to get \
         to Yarm crawling as few metres as possible. How many metres will she crawl? Answer in \
         digits as was done last year.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. Give or take one an explorer at \
         Glenn wants to get to Yarm crawling as few metres as possible. How many metres will \
         she crawl? Answer in digits.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. An explorer at Glenn wants to get \
         to Yarm crawling as few metres as possible. Or not how many metres will she crawl? \
         Answer in digits.",
    );
    defers(
        "In a cave system, six chambers are connected by passages that can be crawled in both \
         directions. Passage lengths, in metres: Glenn-Ingle = 3, Glenn-Linby = 13, Ingle-Linby \
         = 7, Ingle-Marton = 8, Linby-Marton = 15, Linby-Rudby = 10, Linby-Yarm = 11, \
         Marton-Rudby = 4, Marton-Yarm = 4, Rudby-Yarm = 17. Upside down an explorer at Glenn \
         wants to get to Yarm crawling as few metres as possible. How many metres will she \
         crawl? Answer in digits.",
    );
}

#[test]
fn joining_network_in_other_voices() {
    answers(
        "The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other. Gravelling costs, in thousands of \
         pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, Ingle-Linby 12, \
         Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, Quarr-Selby 9, \
         Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel the Quarr-Yarm \
         track. Subject to that, how much must it spend at the very least? Give the total in \
         thousands of pounds, as digits only.",
        "40",
    );
    answers(
        "Minimum budget question. Offices to be networked: Denby, Easby, Hexham, Ingle, Marton, \
         Norby. Possible leased lines and yearly cost (thousand dollars): Denby-Easby 3, \
         Denby-Hexham 18, Easby-Hexham 7, Easby-Ingle 10, Easby-Marton 10, Hexham-Ingle 19, \
         Hexham-Marton 13, Ingle-Marton 17, Ingle-Norby 7, Marton-Norby 15. The Ingle-Marton \
         line is mandatory because of an existing agreement. All offices must be able to \
         communicate, relaying through other offices where necessary. What is the minimum total \
         yearly cost, in thousand dollars? Reply with only the number.",
        "44",
    );
    answers(
        "Suppose a gardener wants eight ponds connected by channels, so that a fish could swim \
         from any pond to every other one. Digging costs in tens of pounds: Barrow-Hexham 11; \
         Barrow-Lowick 4; Hexham-Keld 7; Hexham-Lowick 4; Hexham-Quarr 5; Keld-Lowick 11; \
         Keld-Quarr 3; Lowick-Quarr 16; Quarr-Thorne 15; Quarr-Ulley 8; Quarr-Yarm 14; \
         Thorne-Ulley 14; Thorne-Yarm 9; Ulley-Yarm 10. No other channels are possible. What is \
         the lowest total digging cost, in tens of pounds? Reply with digits only.",
        "43",
    );
    answers(
        "The table lists the footbridges that could be built between seven islets, with prices \
         in thousands of kroner:\n\
         Barrow-Denby - 14\n\
         Denby-Elstow - 7\n\
         Denby-Frome - 15\n\
         Denby-Lowick - 7\n\
         Elstow-Frome - 12\n\
         Elstow-Lowick - 10\n\
         Frome-Lowick - 7\n\
         Lowick-Pelham - 14\n\
         Lowick-Quarr - 3\n\
         Pelham-Quarr - 14\n\
         The mayor has already signed the contract for the Elstow-Frome bridge. People should \
         be able to walk from any islet to any other. How little can the whole set of bridges \
         cost, in thousands of kroner, with the mayor's bridge included? Digits only, please.",
        "57",
    );
}

#[test]
fn joining_network_with_a_further_condition_is_deferred() {
    defers(
        "The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other. Gravelling costs, in thousands of \
         pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, Ingle-Linby 12, \
         Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, Quarr-Selby 9, \
         Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel the Quarr-Yarm \
         track. Subject to that, how much must it spend at the very least? Every place must \
         have two ways out. Give the total in thousands of pounds, as digits only.",
    );
    defers(
        "Minimum budget question. Offices to be networked: Denby, Easby, Hexham, Ingle, Marton, \
         Norby. Possible leased lines and yearly cost (thousand dollars): Denby-Easby 3, \
         Denby-Hexham 18, Easby-Hexham 7, Easby-Ingle 10, Easby-Marton 10, Hexham-Ingle 19, \
         Hexham-Marton 13, Ingle-Marton 17, Ingle-Norby 7, Marton-Norby 15. The Ingle-Marton \
         line is mandatory because of an existing agreement. All offices must be able to \
         communicate, relaying through other offices where necessary. The cheapest one turned \
         out to be sold already. What is the minimum total yearly cost, in thousand dollars? \
         Reply with only the number.",
    );
    defers(
        "Suppose a gardener wants eight ponds connected by channels, so that a fish could swim \
         from any pond to every other one. Digging costs in tens of pounds: Barrow-Hexham 11; \
         Barrow-Lowick 4; Hexham-Keld 7; Hexham-Lowick 4; Hexham-Quarr 5; Keld-Lowick 11; \
         Keld-Quarr 3; Lowick-Quarr 16; Quarr-Thorne 15; Quarr-Ulley 8; Quarr-Yarm 14; \
         Thorne-Ulley 14; Thorne-Yarm 9; Ulley-Yarm 10. No other channels are possible. No \
         place may have more than two connections. What is the lowest total digging cost, in \
         tens of pounds? Reply with digits only.",
    );
    defers(
        "The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other. Gravelling costs, in thousands of \
         pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, Ingle-Linby 12, \
         Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, Quarr-Selby 9, \
         Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel the Quarr-Yarm \
         track. Subject to that, how much must it spend at the very least, if one place may \
         stay unconnected? Give the total in thousands of pounds, as digits only.",
    );
    defers(
        "Minimum budget question. Offices to be networked: Denby, Easby, Hexham, Ingle, Marton, \
         Norby. Possible leased lines and yearly cost (thousand dollars): Denby-Easby 3, \
         Denby-Hexham 18, Easby-Hexham 7, Easby-Ingle 10, Easby-Marton 10, Hexham-Ingle 19, \
         Hexham-Marton 13, Ingle-Marton 17, Ingle-Norby 7, Marton-Norby 15. The Ingle-Marton \
         line is mandatory because of an existing agreement. All offices must be able to \
         communicate, relaying through other offices where necessary. What is the minimum total \
         yearly cost, in thousand dollars, with the first one built twice? Reply with only the \
         number.",
    );
    defers(
        "Everything below is one too many.\n\
         The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other. Gravelling costs, in thousands of \
         pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, Ingle-Linby 12, \
         Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, Quarr-Selby 9, \
         Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel the Quarr-Yarm \
         track. Subject to that, how much must it spend at the very least? Give the total in \
         thousands of pounds, as digits only.",
    );
    defers(
        "The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other. Gravelling costs, in thousands of \
         pounds, are as follows: the first of these no longer counts. Ashby-Ingle 16, \
         Ashby-Linby 7, Ashby-Quarr 14, Ingle-Linby 12, Ingle-Quarr 18, Ingle-Selby 9, \
         Linby-Quarr 19, Linby-Selby 7, Quarr-Selby 9, Quarr-Yarm 13, Selby-Yarm 4. Local law \
         obliges the council to gravel the Quarr-Yarm track. Subject to that, how much must it \
         spend at the very least? Give the total in thousands of pounds, as digits only.",
    );
    defers(
        "The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other. Gravelling costs, in thousands of \
         pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, Ingle-Linby 12, \
         Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, Quarr-Selby 9, \
         Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel the Quarr-Yarm \
         track. Subject to that, how much must it spend at the very least? Give the total in \
         thousands of pounds, as digits only, less the smallest.",
    );
    defers(
        "The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other. Gravelling costs, in thousands of \
         pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, Ingle-Linby 12, \
         Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, Quarr-Selby 9, \
         Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel the Quarr-Yarm \
         track. Subject to that, how much must it spend at the very least? Give the total in \
         thousands of pounds, as digits only. On second thoughts, start with the last one.",
    );
    defers(
        "Four towns must be connected, directly or through other towns: Barrow-Corby and \
         Corby-Denby go together. Possible lines and costs in crowns: Barrow-Corby 5, \
         Barrow-Denby 9, Corby-Denby 7, Corby-Elstow 4, Denby-Elstow 6. What is the least total \
         cost of connecting all the towns? Reply with digits only.",
    );
    defers(
        "The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other backwards. Gravelling costs, in \
         thousands of pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, \
         Ingle-Linby 12, Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, \
         Quarr-Selby 9, Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel \
         the Quarr-Yarm track. Subject to that, how much must it spend at the very least? Give \
         the total in thousands of pounds, as digits only.",
    );
    defers(
        "The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other. Gravelling costs, in thousands of \
         pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, Ingle-Linby 12, \
         Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, Quarr-Selby 9, \
         Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel the Quarr-Yarm \
         track with one hand tied. Subject to that, how much must it spend at the very least? \
         Give the total in thousands of pounds, as digits only.",
    );
    defers(
        "The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other. Gravelling costs, in thousands of \
         pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, Ingle-Linby 12, \
         Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, Quarr-Selby 9, \
         Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel the Quarr-Yarm \
         track. Subject to that, how much must it spend at the very least by the end of the \
         week? Give the total in thousands of pounds, as digits only.",
    );
    defers(
        "The council will gravel some of the tracks between six smallholdings so that one can \
         travel on gravel from any smallholding to any other. Gravelling costs, in thousands of \
         pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, Ingle-Linby 12, \
         Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, Quarr-Selby 9, \
         Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel the Quarr-Yarm \
         track. Subject to that, how much must it spend at the very least? Give the total in \
         thousands of pounds, as digits only as was done last year.",
    );
    defers(
        "Give or take one the council will gravel some of the tracks between six smallholdings \
         so that one can travel on gravel from any smallholding to any other. Gravelling costs, \
         in thousands of pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, \
         Ingle-Linby 12, Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, \
         Quarr-Selby 9, Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel \
         the Quarr-Yarm track. Subject to that, how much must it spend at the very least? Give \
         the total in thousands of pounds, as digits only.",
    );
    defers(
        "Or not the council will gravel some of the tracks between six smallholdings so that \
         one can travel on gravel from any smallholding to any other. Gravelling costs, in \
         thousands of pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, \
         Ingle-Linby 12, Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, \
         Quarr-Selby 9, Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel \
         the Quarr-Yarm track. Subject to that, how much must it spend at the very least? Give \
         the total in thousands of pounds, as digits only.",
    );
    defers(
        "Upside down the council will gravel some of the tracks between six smallholdings so \
         that one can travel on gravel from any smallholding to any other. Gravelling costs, in \
         thousands of pounds, are as follows: Ashby-Ingle 16, Ashby-Linby 7, Ashby-Quarr 14, \
         Ingle-Linby 12, Ingle-Quarr 18, Ingle-Selby 9, Linby-Quarr 19, Linby-Selby 7, \
         Quarr-Selby 9, Quarr-Yarm 13, Selby-Yarm 4. Local law obliges the council to gravel \
         the Quarr-Yarm track. Subject to that, how much must it spend at the very least? Give \
         the total in thousands of pounds, as digits only.",
    );
}

#[test]
fn project_schedule_in_other_voices() {
    answers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: C depends on B; D depends on A and B; E depends on A and C; F \
         depends on B and C; G depends on F; H depends on E; I depends on H. Stages that depend \
         on nothing may start straight away, and stages may overlap as much as is useful. What \
         is the shortest time, in weeks, in which post-production can be completed? Reply with \
         a number and nothing more.",
        "24",
    );
    answers(
        "The restoration of a boat consists of seven tasks. Task P takes 6 weeks, Q takes 6, R \
         takes 6, S takes 3, T takes 4, U takes 8 and V takes 4. The following must be \
         respected: R comes after Q; S comes after Q; T comes after R and S; U comes after T; V \
         comes after S and T. There are plenty of volunteers, so tasks that are ready can all \
         go on at once. What is the smallest number of weeks the restoration can take? Digits \
         only.",
        "24",
    );
    answers(
        "To overhaul an engine, a garage must carry out seven operations. Operation times in \
         hours are P 5, Q 7, R 6, S 5, T 2, U 2, V 5. An operation can go ahead as soon as all \
         operations on which it depends have been finished, and there are enough mechanics that \
         no operation is ever kept waiting for a free pair of hands. The dependencies are as \
         follows: R depends on P; S depends on P and R; T depends on Q and R; U depends on Q \
         and R; V depends on S. In how many hours, at best, is the overhaul complete? Answer \
         with digits only.",
        "21",
    );
    answers(
        "Project data. Tasks (duration in weeks; predecessors): A (2; none); B (3; none); C (8; \
         B); D (2; A); E (2; A); F (2; C); G (8; D, F); H (6; D); I (2; G, H). Tasks whose \
         predecessors are complete may run at the same time without limit. Questions: what is \
         the shortest possible project length in weeks, and how many weeks of delay to task E \
         alone can be absorbed without making the project longer? Return a JSON object with \
         keys \"length\" and \"delay\", integers.",
        "{\"length\":23,\"delay\":19}",
    );
}

#[test]
fn project_schedule_with_a_further_condition_is_deferred() {
    defers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: C depends on B; D depends on A and B; E depends on A and C; F \
         depends on B and C; G depends on F; H depends on E; I depends on H. Stages that depend \
         on nothing may start straight away, and stages may overlap as much as is useful. Only \
         two of these can be under way at a time. What is the shortest time, in weeks, in which \
         post-production can be completed? Reply with a number and nothing more.",
    );
    defers(
        "The restoration of a boat consists of seven tasks. Task P takes 6 weeks, Q takes 6, R \
         takes 6, S takes 3, T takes 4, U takes 8 and V takes 4. The following must be \
         respected: R comes after Q; S comes after Q; T comes after R and S; U comes after T; V \
         comes after S and T. There are plenty of volunteers, so tasks that are ready can all \
         go on at once. After each of them everybody rests for a day. What is the smallest \
         number of weeks the restoration can take? Digits only.",
    );
    defers(
        "To overhaul an engine, a garage must carry out seven operations. Operation times in \
         hours are P 5, Q 7, R 6, S 5, T 2, U 2, V 5. An operation can go ahead as soon as all \
         operations on which it depends have been finished, and there are enough mechanics that \
         no operation is ever kept waiting for a free pair of hands. The dependencies are as \
         follows: R depends on P; S depends on P and R; T depends on Q and R; U depends on Q \
         and R; V depends on S. The longest of them can be halved with extra help. In how many \
         hours, at best, is the overhaul complete? Answer with digits only.",
    );
    defers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: C depends on B; D depends on A and B; E depends on A and C; F \
         depends on B and C; G depends on F; H depends on E; I depends on H. Stages that depend \
         on nothing may start straight away, and stages may overlap as much as is useful. What \
         is the shortest time, in weeks, in which post-production can be completed, if only one \
         task can be done at a time? Reply with a number and nothing more.",
    );
    defers(
        "The restoration of a boat consists of seven tasks. Task P takes 6 weeks, Q takes 6, R \
         takes 6, S takes 3, T takes 4, U takes 8 and V takes 4. The following must be \
         respected: R comes after Q; S comes after Q; T comes after R and S; U comes after T; V \
         comes after S and T. There are plenty of volunteers, so tasks that are ready can all \
         go on at once. What is the smallest number of weeks the restoration can take, starting \
         from the third day? Digits only.",
    );
    defers(
        "Everything below is one too many.\n\
         A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: C depends on B; D depends on A and B; E depends on A and C; F \
         depends on B and C; G depends on F; H depends on E; I depends on H. Stages that depend \
         on nothing may start straight away, and stages may overlap as much as is useful. What \
         is the shortest time, in weeks, in which post-production can be completed? Reply with \
         a number and nothing more.",
    );
    defers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: the first of these no longer counts. C depends on B; D depends on \
         A and B; E depends on A and C; F depends on B and C; G depends on F; H depends on E; I \
         depends on H. Stages that depend on nothing may start straight away, and stages may \
         overlap as much as is useful. What is the shortest time, in weeks, in which \
         post-production can be completed? Reply with a number and nothing more.",
    );
    defers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: C depends on B; D depends on A and B; E depends on A and C; F \
         depends on B and C; G depends on F; H depends on E; I depends on H. Stages that depend \
         on nothing may start straight away, and stages may overlap as much as is useful. What \
         is the shortest time, in weeks, in which post-production can be completed? Reply with \
         a number and nothing more, less the smallest.",
    );
    defers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: C depends on B; D depends on A and B; E depends on A and C; F \
         depends on B and C; G depends on F; H depends on E; I depends on H. Stages that depend \
         on nothing may start straight away, and stages may overlap as much as is useful. What \
         is the shortest time, in weeks, in which post-production can be completed? Reply with \
         a number and nothing more. On second thoughts, start with the last one.",
    );
    defers(
        "Tasks and durations in days: A 4, B 6, C 3, D 5. C must not not be started before A is \
         finished; D needs B and C. Any number of tasks can be done at the same time. What is \
         the least number of days to complete all the tasks? Reply with digits only.",
    );
    defers(
        "Add 5 to the result. Tasks and durations in days: A 4, B 6, C 3, D 5. C needs A; D \
         needs B and C. Any number of tasks can be done at the same time. What is the least \
         number of days to complete all the tasks? Reply with digits only.",
    );
    defers(
        "Tasks and durations in days: A 4, B 6, C 3, D 5. C may not start at once; D needs B \
         and C. Any number of tasks can be done at the same time. What is the least number of \
         days to complete all the tasks? Reply with digits only.",
    );
    defers(
        "Tasks and durations in days: There is a break at 3. A 4, B 6, C 3, D 5. C needs A; D \
         needs B and C. Any number of tasks can be done at the same time. What is the least \
         number of days to complete all the tasks? Reply with digits only.",
    );
    defers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: C depends on B; D depends on A and B; E depends on A and C; F \
         depends on B and C; G depends on F; H depends on E; I depends on H. Stages that depend \
         on nothing may start straight away, and stages may overlap as much as is useful in \
         reverse. What is the shortest time, in weeks, in which post-production can be \
         completed? Reply with a number and nothing more.",
    );
    defers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: C depends on B; D depends on A and B; E depends on A and C; F \
         depends on B and C; G depends on F; H depends on E; I depends on H. Stages that depend \
         on nothing may start straight away, and stages may overlap as much as is useful. What \
         is the shortest time, in weeks, in which post-production can be completed from the \
         other side? Reply with a number and nothing more.",
    );
    defers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: C depends on B; D depends on A and B; E depends on A and C; F \
         depends on B and C; G depends on F; H depends on E; I depends on H. Stages that depend \
         on nothing may start straight away, and stages may overlap as much as is useful. What \
         is the shortest time, in weeks, in which post-production can be completed? Reply with \
         a number and nothing more for the second time.",
    );
    defers(
        "The wrong way round a film's post-production has nine stages, labelled A to I, which \
         last (in weeks) A 4, B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start \
         until the stages it depends on are over: C depends on B; D depends on A and B; E \
         depends on A and C; F depends on B and C; G depends on F; H depends on E; I depends on \
         H. Stages that depend on nothing may start straight away, and stages may overlap as \
         much as is useful. What is the shortest time, in weeks, in which post-production can \
         be completed? Reply with a number and nothing more.",
    );
    defers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. Every other day a stage cannot start until the \
         stages it depends on are over: C depends on B; D depends on A and B; E depends on A \
         and C; F depends on B and C; G depends on F; H depends on E; I depends on H. Stages \
         that depend on nothing may start straight away, and stages may overlap as much as is \
         useful. What is the shortest time, in weeks, in which post-production can be \
         completed? Reply with a number and nothing more.",
    );
    defers(
        "A film's post-production has nine stages, labelled A to I, which last (in weeks) A 4, \
         B 2, C 8, D 3, E 4, F 5, G 6, H 8, I 2. A stage cannot start until the stages it \
         depends on are over: C depends on B; D depends on A and B; E depends on A and C; F \
         depends on B and C; G depends on F; H depends on E; I depends on H. Stages that depend \
         on nothing may start straight away, and stages may overlap as much as is useful. One \
         at a time what is the shortest time, in weeks, in which post-production can be \
         completed? Reply with a number and nothing more.",
    );
}

#[test]
fn shared_workers_in_other_voices() {
    answers(
        "A pair of editors share seven chapters of work. Chapter: hours needed: chapters that \
         must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. What is the minimum number of \
         hours in which the whole set can be edited? Only the number, please.",
        "24",
    );
    answers(
        "There are eight lab experiments and only two identical benches. Times in hours: A: 6, \
         B: 5, C: 6, D: 7, E: 6, F: 5, G: 8, H: 3. Ordering: C after B; D after A and B; E \
         after A; F after B; G after C and D; H after E. An experiment uses one bench from \
         start to finish and cannot be moved or interrupted, and a bench holds one experiment \
         at a time. What is the minimum time in hours to complete all the experiments? Number \
         only.",
        "24",
    );
    answers(
        "Two sisters are cooking a feast. The dishes, with preparation times in minutes, are P \
         2, Q 3, R 3, S 3, T 5, U 3, V 5. Some dishes depend on others being ready: R needs Q; \
         S needs P and Q; T needs P; U needs S; V needs S. Either sister can prepare any dish. \
         Each dish is prepared by one sister without interruption, and neither sister works on \
         more than one dish at a time. How many minutes at least pass before the feast is \
         ready? Digits only.",
        "12",
    );
    answers(
        "Two gardeners share seven jobs in a park. The jobs take these times in hours: P 7, Q \
         7, R 2, S 5, T 5, U 8, V 5. Before a job can start, certain jobs must be finished: R \
         needs Q; S needs P and R; T needs Q and R; U needs Q and R; V needs S. Each job is one \
         gardener's work from beginning to end, each gardener does one job at a time, and it \
         makes no difference which of them does which. What is the least number of hours until \
         everything is done? Digits only.",
        "22",
    );
}

#[test]
fn shared_workers_with_a_further_condition_is_deferred() {
    defers(
        "A pair of editors share seven chapters of work. Chapter: hours needed: chapters that \
         must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. The newer of the two takes \
         twice as long. What is the minimum number of hours in which the whole set can be \
         edited? Only the number, please.",
    );
    defers(
        "There are eight lab experiments and only two identical benches. Times in hours: A: 6, \
         B: 5, C: 6, D: 7, E: 6, F: 5, G: 8, H: 3. Ordering: C after B; D after A and B; E \
         after A; F after B; G after C and D; H after E. An experiment uses one bench from \
         start to finish and cannot be moved or interrupted, and a bench holds one experiment \
         at a time. A break follows each of them. What is the minimum time in hours to complete \
         all the experiments? Number only.",
    );
    defers(
        "Two sisters are cooking a feast. The dishes, with preparation times in minutes, are P \
         2, Q 3, R 3, S 3, T 5, U 3, V 5. Some dishes depend on others being ready: R needs Q; \
         S needs P and Q; T needs P; U needs S; V needs S. Either sister can prepare any dish. \
         Each dish is prepared by one sister without interruption, and neither sister works on \
         more than one dish at a time. The two of them may share a piece of work. How many \
         minutes at least pass before the feast is ready? Digits only.",
    );
    defers(
        "A pair of editors share seven chapters of work. Chapter: hours needed: chapters that \
         must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. What is the minimum number of \
         hours in which the whole set can be edited, if one of them starts later? Only the \
         number, please.",
    );
    defers(
        "There are eight lab experiments and only two identical benches. Times in hours: A: 6, \
         B: 5, C: 6, D: 7, E: 6, F: 5, G: 8, H: 3. Ordering: C after B; D after A and B; E \
         after A; F after B; G after C and D; H after E. An experiment uses one bench from \
         start to finish and cannot be moved or interrupted, and a bench holds one experiment \
         at a time. What is the minimum time in hours to complete all the experiments, when one \
         of them is twice as fast? Number only.",
    );
    defers(
        "Everything below is one too many.\n\
         A pair of editors share seven chapters of work. Chapter: hours needed: chapters that \
         must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. What is the minimum number of \
         hours in which the whole set can be edited? Only the number, please.",
    );
    defers(
        "A pair of editors share seven chapters of work. Chapter: the first of these no longer \
         counts. hours needed: chapters that must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. What is the minimum number of \
         hours in which the whole set can be edited? Only the number, please.",
    );
    defers(
        "A pair of editors share seven chapters of work. Chapter: hours needed: chapters that \
         must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. What is the minimum number of \
         hours in which the whole set can be edited? Only the number, please, less the \
         smallest.",
    );
    defers(
        "A pair of editors share seven chapters of work. Chapter: hours needed: chapters that \
         must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. What is the minimum number of \
         hours in which the whole set can be edited? Only the number, please. On second \
         thoughts, start with the last one.",
    );
    defers(
        "Add 5 to the result. Two workers do five tasks. Hours: A 4, B 6, C 3, D 5, E 2. C \
         needs A; D needs B. Each task is done by one worker without interruption, a worker \
         does one task at a time, and either worker can do any task. What is the least number \
         of hours to finish all the tasks? Reply with digits only.",
    );
    defers(
        "Workers do five tasks. Hours: A 4, B 6, C 3, D 5, E 2. C needs A; D needs B. Each task \
         is done by one worker without interruption, a worker does one task at a time, and \
         either worker can do any task. What is the least number of hours to finish all the \
         tasks? Reply with digits only.",
    );
    defers(
        "A pair of editors share seven chapters of work backwards. Chapter: hours needed: \
         chapters that must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. What is the minimum number of \
         hours in which the whole set can be edited? Only the number, please.",
    );
    defers(
        "A pair of editors share seven chapters of work. Chapter: hours needed: chapters that \
         must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another with one hand tied. Either editor may take any chapter. What is the \
         minimum number of hours in which the whole set can be edited? Only the number, please.",
    );
    defers(
        "A pair of editors share seven chapters of work. Chapter: hours needed: chapters that \
         must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter by the end of the week. What is \
         the minimum number of hours in which the whole set can be edited? Only the number, \
         please.",
    );
    defers(
        "A pair of editors share seven chapters of work. Chapter: hours needed: chapters that \
         must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. What is the minimum number of \
         hours in which the whole set can be edited as was done last year? Only the number, \
         please.",
    );
    defers(
        "Give or take one a pair of editors share seven chapters of work. Chapter: hours \
         needed: chapters that must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. What is the minimum number of \
         hours in which the whole set can be edited? Only the number, please.",
    );
    defers(
        "A pair of editors share seven chapters of work. Chapter: hours needed: chapters that \
         must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. Or not what is the minimum \
         number of hours in which the whole set can be edited? Only the number, please.",
    );
    defers(
        "Upside down a pair of editors share seven chapters of work. Chapter: hours needed: \
         chapters that must be edited first\n\
         P: 8: none\n\
         Q: 7: none\n\
         R: 8: P\n\
         S: 5: R\n\
         T: 3: Q and R\n\
         U: 6: Q\n\
         V: 5: R and U\n\
         An editor deals with a single chapter at a time and sees it through to the end before \
         picking up another. Either editor may take any chapter. What is the minimum number of \
         hours in which the whole set can be edited? Only the number, please.",
    );
}

#[test]
fn fewest_containers_in_other_voices() {
    answers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container. What is the least number of \
         containers that will do? Reply using digits only.",
        "5",
    );
    answers(
        "Loading plan needed. Trucks: any number, each with a load limit of 70 tonnes. Machines \
         to move (tonnes): 42, 42, 38, 36, 36, 34, 32, 18. A machine cannot be dismantled, so \
         it rides on one truck. What is the minimum number of trucks? Digits only.",
        "5",
    );
    answers(
        "Disk space puzzle: eight database dumps take up 32, 30, 23, 19, 13, 12, 11 and 8 GB. \
         They are to be archived on disks with 50 GB each; a dump may not be spread over \
         several disks. Determine the minimum number of disks. Reply with digits only.",
        "4",
    );
    answers(
        "A video archive holds clips of these sizes in GB: 33, 27, 26, 25, 21, 21, 21, 19, 18, \
         18. Each clip is to be stored whole on a memory stick with a capacity of 50 GB. How \
         many memory sticks, at the very least, must be bought to store all ten clips? Respond \
         with digits only.",
        "6",
    );
}

#[test]
fn fewest_containers_with_a_further_condition_is_deferred() {
    defers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container. The first two must be kept apart. \
         What is the least number of containers that will do? Reply using digits only.",
    );
    defers(
        "Loading plan needed. Trucks: any number, each with a load limit of 70 tonnes. Machines \
         to move (tonnes): 42, 42, 38, 36, 36, 34, 32, 18. A machine cannot be dismantled, so \
         it rides on one truck. Each also has to hold its own packing. What is the minimum \
         number of trucks? Digits only.",
    );
    defers(
        "Disk space puzzle: eight database dumps take up 32, 30, 23, 19, 13, 12, 11 and 8 GB. \
         They are to be archived on disks with 50 GB each; a dump may not be spread over \
         several disks. No more than two may go together. Determine the minimum number of \
         disks. Reply with digits only.",
    );
    defers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container. What is the least number of \
         containers that will do, if two of them may be left behind? Reply using digits only.",
    );
    defers(
        "Loading plan needed. Trucks: any number, each with a load limit of 70 tonnes. Machines \
         to move (tonnes): 42, 42, 38, 36, 36, 34, 32, 18. A machine cannot be dismantled, so \
         it rides on one truck. What is the minimum number of trucks, when the first is half \
         full? Digits only.",
    );
    defers(
        "Everything below is one too many.\n\
         Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container. What is the least number of \
         containers that will do? Reply using digits only.",
    );
    defers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container. What is the least number of \
         containers that will do? Reply using digits only, less the smallest.",
    );
    defers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container. What is the least number of \
         containers that will do? Reply using digits only. On second thoughts, start with the \
         last one.",
    );
    defers(
        "Take 90 off the answer. Pieces of 57, 51, 50, 49, 42, 34 and 24 cm are to be cut from \
         planks of 90 cm. Each piece must be cut from a single plank. What is the smallest \
         number of planks needed? Reply with digits only.",
    );
    defers(
        "Nine statues are to be shipped by sea backwards. Their weights, in tonnes, are 34, 30, \
         29, 28, 28, 27, 25, 24 and 15, and no container may be loaded with more than 60 \
         tonnes. Each statue obviously has to go in a single container. What is the least \
         number of containers that will do? Reply using digits only.",
    );
    defers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes with \
         one hand tied. Each statue obviously has to go in a single container. What is the \
         least number of containers that will do? Reply using digits only.",
    );
    defers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container by the end of the week. What is the \
         least number of containers that will do? Reply using digits only.",
    );
    defers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container. What is the least number of \
         containers that will do as was done last year? Reply using digits only.",
    );
    defers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container. Give or take one what is the least \
         number of containers that will do? Reply using digits only.",
    );
    defers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container. Or not what is the least number of \
         containers that will do? Reply using digits only.",
    );
    defers(
        "Nine statues are to be shipped by sea. Their weights, in tonnes, are 34, 30, 29, 28, \
         28, 27, 25, 24 and 15, and no container may be loaded with more than 60 tonnes. Each \
         statue obviously has to go in a single container. Upside down what is the least number \
         of containers that will do? Reply using digits only.",
    );
}

#[test]
fn fewest_coins_in_other_voices() {
    answers(
        "A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change. What is the minimum number of coins a driver \
         has to insert? Give only digits.",
        "4",
    );
    answers(
        "In a board game, money comes in tokens of 1, 11, 25 and 29 gold. A player must pay a \
         fine of exactly 44 gold; the bank keeps any excess and gives nothing back, so he wants \
         to pay the exact sum. What is the smallest number of tokens he can use? Reply with one \
         number only.",
        "4",
    );
    answers(
        "A vending machine takes 1, 13, 17 and 18 penny coins and does not give change. What is \
         the fewest coins with which one can pay for a snack priced at exactly 88 pennies? \
         Digits only.",
        "5",
    );
    answers(
        "Stamps are sold in values of 1, 11, 22 and 23 cents. A letter needs postage of exactly \
         88 cents. What is the smallest number of stamps that gives this postage? Answer with \
         digits only.",
        "4",
    );
}

#[test]
fn fewest_coins_with_a_further_condition_is_deferred() {
    defers(
        "A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change. Each of these can be used only once. What is \
         the minimum number of coins a driver has to insert? Give only digits.",
    );
    defers(
        "In a board game, money comes in tokens of 1, 11, 25 and 29 gold. A player must pay a \
         fine of exactly 44 gold; the bank keeps any excess and gives nothing back, so he wants \
         to pay the exact sum. The largest is no longer accepted. What is the smallest number \
         of tokens he can use? Reply with one number only.",
    );
    defers(
        "A vending machine takes 1, 13, 17 and 18 penny coins and does not give change. A tip \
         of one coin is added. What is the fewest coins with which one can pay for a snack \
         priced at exactly 88 pennies? Digits only.",
    );
    defers(
        "A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change. What is the minimum number of coins a driver \
         has to insert, if he has only two of each? Give only digits.",
    );
    defers(
        "In a board game, money comes in tokens of 1, 11, 25 and 29 gold. A player must pay a \
         fine of exactly 44 gold; the bank keeps any excess and gives nothing back, so he wants \
         to pay the exact sum. What is the smallest number of tokens he can use, without the \
         smallest coin? Reply with one number only.",
    );
    defers(
        "Everything below is one too many.\n\
         A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change. What is the minimum number of coins a driver \
         has to insert? Give only digits.",
    );
    defers(
        "A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change. What is the minimum number of coins a driver \
         has to insert? Give only digits, less the smallest.",
    );
    defers(
        "A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change. What is the minimum number of coins a driver \
         has to insert? Give only digits. On second thoughts, start with the last one.",
    );
    defers(
        "Coins of 1, 5, 13 and 28 crowns are in use, and there are plenty of each. The figure \
         for 5 is wrong by one. A bill of exactly 50 crowns is to be paid with as few coins as \
         possible, and no change is given. Reply with only a JSON array of the coin values, \
         largest first, one entry per coin.",
    );
    defers(
        "Coins of 1, 5, 13 and 28 crowns are in use, and there are plenty of each. A bill of \
         exactly 50 crowns is to be paid with as few coins as possible, and no change is given. \
         Reply with only a JSON array of the coin values, largest least first, one entry per \
         coin.",
    );
    defers(
        "A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change upside down. What is the minimum number of \
         coins a driver has to insert? Give only digits.",
    );
    defers(
        "A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change. What is the minimum number of coins a driver \
         has to insert in half the time? Give only digits.",
    );
    defers(
        "A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change. What is the minimum number of coins a driver \
         has to insert? Give only digits minus one.",
    );
    defers(
        "A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change more than once. What is the minimum number of \
         coins a driver has to insert? Give only digits.",
    );
    defers(
        "Give or take one a parking meter accepts only 1, 11, 14 and 25 cent coins and must be \
         fed exactly 56 cents, since it does not return change. What is the minimum number of \
         coins a driver has to insert? Give only digits.",
    );
    defers(
        "A parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed exactly 56 \
         cents, since it does not return change. Or not what is the minimum number of coins a \
         driver has to insert? Give only digits.",
    );
    defers(
        "Upside down a parking meter accepts only 1, 11, 14 and 25 cent coins and must be fed \
         exactly 56 cents, since it does not return change. What is the minimum number of coins \
         a driver has to insert? Give only digits.",
    );
}

#[test]
fn best_load_in_other_voices() {
    answers(
        "The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars? Digits only.",
        "58",
    );
    answers(
        "A pedlar's cart carries 11 kg. At market he expects to make the following profit: \
         easel, 2 kg, profit 13 shillings; rope, 5 kg, profit 27 shillings; net, 2 kg, profit \
         10 shillings; oar, 7 kg, profit 30 shillings; gong, 2 kg, profit 9 shillings; winch, 4 \
         kg, profit 12 shillings. He has one of each and will not break anything up. What is \
         the greatest profit he can make from a single trip? Answer in shillings, digits only.",
        "59",
    );
    answers(
        "A climber's rucksack must not weigh over 20 kg. She rates each possible item by weight \
         and usefulness: hammock: 7 kg, usefulness 25, drill: 3 kg, usefulness 13, mirror: 5 \
         kg, usefulness 26, bellows: 2 kg, usefulness 6, oar: 9 kg, usefulness 46, lantern: 2 \
         kg, usefulness 8, chisel: 9 kg, usefulness 40. She either takes an item or leaves it \
         at home; nothing can be halved. Which items give the greatest combined usefulness? \
         Send back only a JSON array with the item names in alphabetical order.",
        "[\"chisel\",\"lantern\",\"oar\"]",
    );
    answers(
        "A kayaker can stow 18 kg and no more. For every piece of gear she has noted the weight \
         and how many points it is worth to her: hammock 7 kg, 35 points; mallet 8 kg, 28 \
         points; gong 5 kg, 16 points; icebox 2 kg, 10 points; tarp 6 kg, 25 points; funnel 8 \
         kg, 25 points. Gear cannot be cut up. Which gear should she stow to collect the most \
         points? Give the names as a JSON array in alphabetical order with no other text.",
        "[\"gong\",\"hammock\",\"tarp\"]",
    );
}

#[test]
fn best_load_with_a_further_condition_is_deferred() {
    defers(
        "The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. The first two cannot both be taken. What \
         is the largest total fee the pilot can earn on one flight, in dollars? Digits only.",
    );
    defers(
        "A pedlar's cart carries 11 kg. At market he expects to make the following profit: \
         easel, 2 kg, profit 13 shillings; rope, 5 kg, profit 27 shillings; net, 2 kg, profit \
         10 shillings; oar, 7 kg, profit 30 shillings; gong, 2 kg, profit 9 shillings; winch, 4 \
         kg, profit 12 shillings. He has one of each and will not break anything up. At least \
         four must be taken. What is the greatest profit he can make from a single trip? Answer \
         in shillings, digits only.",
    );
    defers(
        "A climber's rucksack must not weigh over 20 kg. She rates each possible item by weight \
         and usefulness: hammock: 7 kg, usefulness 25, drill: 3 kg, usefulness 13, mirror: 5 \
         kg, usefulness 26, bellows: 2 kg, usefulness 6, oar: 9 kg, usefulness 46, lantern: 2 \
         kg, usefulness 8, chisel: 9 kg, usefulness 40. She either takes an item or leaves it \
         at home; nothing can be halved. Parts of them may be taken. Which items give the \
         greatest combined usefulness? Send back only a JSON array with the item names in \
         alphabetical order.",
    );
    defers(
        "The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars, when no more than two are taken? Digits only.",
    );
    defers(
        "A pedlar's cart carries 11 kg. At market he expects to make the following profit: \
         easel, 2 kg, profit 13 shillings; rope, 5 kg, profit 27 shillings; net, 2 kg, profit \
         10 shillings; oar, 7 kg, profit 30 shillings; gong, 2 kg, profit 9 shillings; winch, 4 \
         kg, profit 12 shillings. He has one of each and will not break anything up. What is \
         the greatest profit he can make from a single trip, if each can be taken twice? Answer \
         in shillings, digits only.",
    );
    defers(
        "A climber's rucksack must not weigh over 20 kg. She rates each possible item by weight \
         and usefulness: hammock: 7 kg, usefulness 25, drill: 3 kg, usefulness 13, mirror: 5 \
         kg, usefulness 26, bellows: 2 kg, usefulness 6, oar: 9 kg, usefulness 46, lantern: 2 \
         kg, usefulness 8, all except chisel: 9 kg, usefulness 40. She either takes an item or \
         leaves it at home; nothing can be halved. Which items give the greatest combined \
         usefulness? Send back only a JSON array with the item names in alphabetical order.",
    );
    defers(
        "Everything below is one too many.\n\
         The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars? Digits only.",
    );
    defers(
        "The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: the first of these no longer counts. 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars? Digits only.",
    );
    defers(
        "The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars? Digits only, less the smallest.",
    );
    defers(
        "The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars? Digits only. On second thoughts, start with the \
         last one.",
    );
    defers(
        "The hold of a small plane has room for 14 kg of freight backwards. These six \
         consignments are on offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars? Digits only.",
    );
    defers(
        "The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused with one hand tied. What is the largest \
         total fee the pilot can earn on one flight, in dollars? Digits only.",
    );
    defers(
        "The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars by the end of the week? Digits only.",
    );
    defers(
        "The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars? Digits only as was done last year.",
    );
    defers(
        "The wrong way round the hold of a small plane has room for 14 kg of freight. These six \
         consignments are on offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars? Digits only.",
    );
    defers(
        "The hold of a small plane has room for 14 kg of freight. These six consignments are on \
         offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. Every other day what is the largest total \
         fee the pilot can earn on one flight, in dollars? Digits only.",
    );
    defers(
        "One at a time the hold of a small plane has room for 14 kg of freight. These six \
         consignments are on offer, each with the fee paid for carrying it:\n\
         mirror: 2 kg, fee 9 dollars\n\
         lathe: 7 kg, fee 29 dollars\n\
         pump: 5 kg, fee 17 dollars\n\
         stove: 3 kg, fee 9 dollars\n\
         mallet: 8 kg, fee 36 dollars\n\
         griddle: 5 kg, fee 20 dollars\n\
         A consignment is accepted whole or refused. What is the largest total fee the pilot \
         can earn on one flight, in dollars? Digits only.",
    );
}

#[test]
fn grid_routes_in_other_voices() {
    answers(
        "City blocks form a square grid. A taxi goes from corner (0,0) to corner (5,3), always \
         driving north or east and never doubling back. Roadworks have closed the corners \
         (3,0), (3,1) and (3,3), so the taxi cannot drive through them. Count the routes open \
         to the taxi. Digits only.",
        "12",
    );
    answers(
        "How many shortest paths are there along grid lines from (0,0) to (4,3) that avoid the \
         points (1,1) and (1,2)? A path goes one unit right or one unit up at every step. Reply \
         with digits only.",
        "11",
    );
    answers(
        "A token starts at (0,0) on a board. Each turn a player slides it one square to the \
         right or one square up. The squares (2,0) and (2,5) are holes, and the token must \
         never be on a hole. In how many different ways can the token reach (5,5)? Reply with \
         only the number.",
        "176",
    );
    answers(
        "On squared paper, a line is drawn from (1,1) to (5,5) by joining unit segments, each \
         going either right or up. The line may not go through any of the points (2,3) and \
         (4,2). How many such lines can be drawn? Answer with digits only.",
        "24",
    );
}

#[test]
fn grid_routes_with_a_further_condition_is_deferred() {
    defers(
        "City blocks form a square grid. A taxi goes from corner (0,0) to corner (5,3), always \
         driving north or east and never doubling back. Roadworks have closed the corners \
         (3,0), (3,1) and (3,3), so the taxi cannot drive through them. Diagonal steps are \
         allowed as well. Count the routes open to the taxi. Digits only.",
    );
    defers(
        "Two steps up in a row are not allowed. How many shortest paths are there along grid \
         lines from (0,0) to (4,3) that avoid the points (1,1) and (1,2)? A path goes one unit \
         right or one unit up at every step. Reply with digits only.",
    );
    defers(
        "A token starts at (0,0) on a board. Each turn a player slides it one square to the \
         right or one square up. The squares (2,0) and (2,5) are holes, and the token must \
         never be on a hole. The path must pass through the middle. In how many different ways \
         can the token reach (5,5)? Reply with only the number.",
    );
    defers(
        "How many shortest paths are there along grid lines from (0,0) to (4,3) that avoid the \
         points (1,1) and (1,2), if it may cross one closed point? A path goes one unit right \
         or one unit up at every step. Reply with digits only.",
    );
    defers(
        "A token starts at (0,0) on a board. Each turn a player slides it one square to the \
         right or one square up. The squares (2,0) and (2,5) are holes, and the token must \
         never be on a hole. In how many different ways can the token reach (5,5), without two \
         steps up in a row? Reply with only the number.",
    );
    defers(
        "Everything below is one too many.\n\
         City blocks form a square grid. A taxi goes from corner (0,0) to corner (5,3), always \
         driving north or east and never doubling back. Roadworks have closed the corners \
         (3,0), (3,1) and (3,3), so the taxi cannot drive through them. Count the routes open \
         to the taxi. Digits only.",
    );
    defers(
        "City blocks form a square grid. A taxi goes from corner (0,0) to corner (5,3), always \
         driving north or east and never doubling back. Roadworks have closed the corners \
         (3,0), (3,1) and (3,3), so the taxi cannot drive through them. Count the routes open \
         to the taxi. Digits only, less the smallest.",
    );
    defers(
        "City blocks form a square grid. A taxi goes from corner (0,0) to corner (5,3), always \
         driving north or east and never doubling back. Roadworks have closed the corners \
         (3,0), (3,1) and (3,3), so the taxi cannot drive through them. Count the routes open \
         to the taxi. Digits only. On second thoughts, start with the last one.",
    );
    defers(
        "A token moves on a grid from (0,0) to (4,4), each step one to the right or one up. The \
         points (1,2) and (3,3) cannot both be used. How many different paths are there? Reply \
         with digits only.",
    );
    defers(
        "A token moves on a grid from (0,0) to (4,4). Permitted steps: The big one does not \
         count. One to the right or one up. How many different paths are there? Reply with \
         digits only.",
    );
    defers(
        "City blocks form a square grid in reverse. A taxi goes from corner (0,0) to corner \
         (5,3), always driving north or east and never doubling back. Roadworks have closed the \
         corners (3,0), (3,1) and (3,3), so the taxi cannot drive through them. Count the \
         routes open to the taxi. Digits only.",
    );
    defers(
        "City blocks form a square grid. A taxi goes from corner (0,0) to corner (5,3), always \
         driving north or east and never doubling back from the other side. Roadworks have \
         closed the corners (3,0), (3,1) and (3,3), so the taxi cannot drive through them. \
         Count the routes open to the taxi. Digits only.",
    );
    defers(
        "City blocks form a square grid. A taxi goes from corner (0,0) to corner (5,3), always \
         driving north or east and never doubling back. Roadworks have closed the corners \
         (3,0), (3,1) and (3,3), so the taxi cannot drive through them for the second time. \
         Count the routes open to the taxi. Digits only.",
    );
    defers(
        "City blocks form a square grid. Give or take one a taxi goes from corner (0,0) to \
         corner (5,3), always driving north or east and never doubling back. Roadworks have \
         closed the corners (3,0), (3,1) and (3,3), so the taxi cannot drive through them. \
         Count the routes open to the taxi. Digits only.",
    );
    defers(
        "City blocks form a square grid. Or not a taxi goes from corner (0,0) to corner (5,3), \
         always driving north or east and never doubling back. Roadworks have closed the \
         corners (3,0), (3,1) and (3,3), so the taxi cannot drive through them. Count the \
         routes open to the taxi. Digits only.",
    );
    defers(
        "City blocks form a square grid. Upside down a taxi goes from corner (0,0) to corner \
         (5,3), always driving north or east and never doubling back. Roadworks have closed the \
         corners (3,0), (3,1) and (3,3), so the taxi cannot drive through them. Count the \
         routes open to the taxi. Digits only.",
    );
}

#[test]
fn measuring_jugs_in_other_voices() {
    answers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: fill a vase to the top; pour a vase's entire contents down the \
         sink; and tip one vase into the other, stopping once the vase you are tipping is empty \
         or the other is full. Each of these is one move. What is the smallest number of moves \
         that gets you exactly 4 pints in the larger vase? Reply with digits only.",
        "12",
    );
    answers(
        "A cook has only a 6-cup pot and a 13-cup pot, both empty, and needs exactly 2 cups of \
         water in one of them. She can fill a pot at the tap, pour a pot out into the sink, or \
         pour water from one pot to the other until one is empty or the other is full. If each \
         of these counts as a step, what is the least number of steps she needs? Answer with \
         only the number.",
        "10",
    );
    answers(
        "Two tanks, A with a capacity of 7 litres and B with a capacity of 10 litres, are empty \
         to begin with. One operation consists of filling a tank completely, emptying a tank \
         completely, or pumping water from one tank to the other until the first is empty or \
         the second is full. What is the minimum number of operations needed for either tank to \
         contain exactly 4 litres? Give the number only.",
        "4",
    );
    answers(
        "With an unmarked 3-litre jar and an unmarked 8-litre jar, how many moves does it take, \
         at minimum, to get exactly 1 litres of water in one jar? The jars are empty at first. \
         In a move you fill a jar to the brim from the well, empty a jar on the ground, or pour \
         one jar into the other until the first jar is empty or the second jar is full. Digits \
         only.",
        "6",
    );
}

#[test]
fn measuring_jugs_with_a_further_condition_is_deferred() {
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: fill a vase to the top; pour a vase's entire contents down the \
         sink; and tip one vase into the other, stopping once the vase you are tipping is empty \
         or the other is full. Each of these is one move. The larger one starts full. What is \
         the smallest number of moves that gets you exactly 4 pints in the larger vase? Reply \
         with digits only.",
    );
    defers(
        "A cook has only a 6-cup pot and a 13-cup pot, both empty, and needs exactly 2 cups of \
         water in one of them. She can fill a pot at the tap, pour a pot out into the sink, or \
         pour water from one pot to the other until one is empty or the other is full. The \
         other one must end up empty. If each of these counts as a step, what is the least \
         number of steps she needs? Answer with only the number.",
    );
    defers(
        "Two tanks, A with a capacity of 7 litres and B with a capacity of 10 litres, are empty \
         to begin with. One operation consists of filling a tank completely, emptying a tank \
         completely, or pumping water from one tank to the other until the first is empty or \
         the second is full. Emptying does not count. What is the minimum number of operations \
         needed for either tank to contain exactly 4 litres? Give the number only.",
    );
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: fill a vase to the top; pour a vase's entire contents down the \
         sink; and tip one vase into the other, stopping once the vase you are tipping is empty \
         or the other is full. Each of these is one move. What is the smallest number of moves \
         that gets you exactly 4 pints in the larger vase, with as little water as possible? \
         Reply with digits only.",
    );
    defers(
        "A cook has only a 6-cup pot and a 13-cup pot, both empty, and needs exactly 2 cups of \
         water in one of them. She can fill a pot at the tap, pour a pot out into the sink, or \
         pour water from one pot to the other until one is empty or the other is full. If each \
         of these counts as a step, what is the least number of steps she needs, if the smaller \
         one leaks? Answer with only the number.",
    );
    defers(
        "You have two empty unmarked jugs of 5 and 14 litres and a tap. You may fill a jug, \
         empty a jug, or pour one jug into the other until the first is empty or the second is \
         full. In the end 2 litres can stand in the smaller jug only. What is the fewest moves \
         until one jug holds exactly 2 litres? Reply with digits only.",
    );
    defers(
        "Everything below is one too many.\n\
         You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: fill a vase to the top; pour a vase's entire contents down the \
         sink; and tip one vase into the other, stopping once the vase you are tipping is empty \
         or the other is full. Each of these is one move. What is the smallest number of moves \
         that gets you exactly 4 pints in the larger vase? Reply with digits only.",
    );
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: the first of these no longer counts. fill a vase to the top; \
         pour a vase's entire contents down the sink; and tip one vase into the other, stopping \
         once the vase you are tipping is empty or the other is full. Each of these is one \
         move. What is the smallest number of moves that gets you exactly 4 pints in the larger \
         vase? Reply with digits only.",
    );
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: fill a vase to the top; pour a vase's entire contents down the \
         sink; and tip one vase into the other, stopping once the vase you are tipping is empty \
         or the other is full. Each of these is one move. What is the smallest number of moves \
         that gets you exactly 4 pints in the larger vase? Reply with digits only, less the \
         smallest.",
    );
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: fill a vase to the top; pour a vase's entire contents down the \
         sink; and tip one vase into the other, stopping once the vase you are tipping is empty \
         or the other is full. Each of these is one move. What is the smallest number of moves \
         that gets you exactly 4 pints in the larger vase? Reply with digits only. On second \
         thoughts, start with the last one.",
    );
    defers(
        "You have an unmarked 5-litre jug and an unmarked 14-litre jug, both empty, and a tap. \
         You may fill a jug, empty a jug, or pour one jug into the other until the first is \
         empty or the second is full. Forget about the 5-litre jug. What is the smallest number \
         of moves after which one jug holds exactly 2 litres? Reply with digits only.",
    );
    defers(
        "You have an unmarked 5-litre jug and an unmarked 14-litre jug, both empty, and a tap. \
         You may fill a jug, empty a jug, or pour one jug into the other until the first is \
         empty or the second is full. The answer should be given modulo 2. What is the smallest \
         number of moves after which one jug holds exactly 2 litres? Reply with digits only.",
    );
    defers(
        "You have an unmarked 5-litre jug and an unmarked 14-litre jug, both empty, and a tap. \
         You may fill a jug, empty a jug, or pour one jug into the other until the first is \
         empty or the second is full. The 5 was a slip of the pen for 6. What is the smallest \
         number of moves after which one jug holds exactly 2 litres? Reply with digits only.",
    );
    defers(
        "You have an unmarked 5-litre jug and an unmarked 14-litre jug, both empty, and a tap. \
         You may fill a jug, empty a jug, or pour one jug into the other until the first is \
         empty or the second is full. What is the smallest number of moves after which one jug \
         holds exactly 2 litres? The 2 one litres can end up in either jug. Reply with digits \
         only.",
    );
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full backwards. The \
         only things you can do are: fill a vase to the top; pour a vase's entire contents down \
         the sink; and tip one vase into the other, stopping once the vase you are tipping is \
         empty or the other is full. Each of these is one move. What is the smallest number of \
         moves that gets you exactly 4 pints in the larger vase? Reply with digits only.",
    );
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: fill a vase to the top; pour a vase's entire contents down the \
         sink; and tip one vase into the other, stopping once the vase you are tipping is empty \
         or the other is full with one hand tied. Each of these is one move. What is the \
         smallest number of moves that gets you exactly 4 pints in the larger vase? Reply with \
         digits only.",
    );
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: fill a vase to the top; pour a vase's entire contents down the \
         sink; and tip one vase into the other, stopping once the vase you are tipping is empty \
         or the other is full. Each of these is one move by the end of the week. What is the \
         smallest number of moves that gets you exactly 4 pints in the larger vase? Reply with \
         digits only.",
    );
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: fill a vase to the top; pour a vase's entire contents down the \
         sink; and tip one vase into the other, stopping once the vase you are tipping is empty \
         or the other is full. Each of these is one move. What is the smallest number of moves \
         that gets you exactly 4 pints in the larger vase as was done last year? Reply with \
         digits only.",
    );
    defers(
        "Give or take one you start with two empty vases that hold 5 pints and 8 pints when \
         full. The only things you can do are: fill a vase to the top; pour a vase's entire \
         contents down the sink; and tip one vase into the other, stopping once the vase you \
         are tipping is empty or the other is full. Each of these is one move. What is the \
         smallest number of moves that gets you exactly 4 pints in the larger vase? Reply with \
         digits only.",
    );
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. Or not the \
         only things you can do are: fill a vase to the top; pour a vase's entire contents down \
         the sink; and tip one vase into the other, stopping once the vase you are tipping is \
         empty or the other is full. Each of these is one move. What is the smallest number of \
         moves that gets you exactly 4 pints in the larger vase? Reply with digits only.",
    );
    defers(
        "You start with two empty vases that hold 5 pints and 8 pints when full. The only \
         things you can do are: fill a vase to the top; pour a vase's entire contents down the \
         sink; and tip one vase into the other, stopping once the vase you are tipping is empty \
         or the other is full. Each of these is one move. Upside down what is the smallest \
         number of moves that gets you exactly 4 pints in the larger vase? Reply with digits \
         only.",
    );
}
