//! The patterns, one for each rule, in the dialect of Python's `re`: see `pattern.rs`.
//!
//! The first part of a name is the module that uses it.

use crate::pattern::Pattern;

// ---- parts that several patterns have ------------------------------------------------------

/// Up to six spaces, with one line break among them.
macro_rules! gap {
    () => {
        r"[^\S\n]{0,3}\n?[^\S\n]{0,3}"
    };
}
/// Scales, shortened.
macro_rules! short_scales {
    () => {
        r"(?i:mio|mrd|tsd|mill|mln|mn|mia|bn)"
    };
}
/// A currency beside the scale of a header.
macro_rules! header_money {
    () => {
        r"(?:[€$£₹]|\bRs\b\.?|\b(?:[A-Z]{3}|euros?|kr)\b\.?)"
    };
}
/// The money of the languages that shorten a million to `mill`.
macro_rules! nordic_or_euro {
    () => {
        r"(?:€|\b(?:NOK|SEK|DKK|ISK|EUR|CHF|euros?|kroner)\b|\bkr\b\.?)"
    };
}
/// Scales in English, whole.
macro_rules! full_scales {
    () => {
        r"(?i:thousand|million|billion|trillion|crores?|lakhs?|lacs?|cr)"
    };
}
/// The marks of currencies.
macro_rules! marks {
    () => {
        r"(?:(?<![A-Za-z])(?:(?:US|HK|NZ|NT|MX|CA|AU|SG|A|C|S|R)\$|(?:zł|Kč)(?!\w))|[₹$€£¥₨₩₦₱₺฿₫₪₽₴₵])"
    };
}
/// The codes that count wherever they stand: those of `COMMON` in `vocab.rs`.
macro_rules! codes {
    () => {
        r"(?:AED|AUD|BDT|BHD|BRL|CAD|CHF|CNY|CZK|DKK|EGP|EUR|GBP|HKD|HUF|IDR|ILS|INR|JPY|KES|KRW|KWD|LKR|MUR|MXN|MYR|NGN|NOK|NPR|NZD|OMR|PHP|PKR|PLN|QAR|RUB|SAR|SCR|SEK|SGD|THB|TWD|USD|VND|ZAR)"
    };
}
/// What stands before a figure that a ratio is worked out from.
macro_rules! kinds_of_figure {
    () => {
        r"(?:net|total|gross|average|avg\.?|adj\.?|adjusted|operating|current|fixed|working|tangible|risk[\s-]weighted|shareholders?'?|free|trade|interest|book|bad|long[\s-]term|short[\s-]term|other)"
    };
}
/// Numbers in words.
macro_rules! number_words {
    () => {
        r"(?:one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|seventeen|eighteen|nineteen|twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety|half|quarter|dozen|hundred|couple\sof)"
    };
}
/// What a ratio is worked out from.
macro_rules! figures {
    () => {
        r"debts?|borrowings?|loans?|advances|credit|deposits?|equity|capital(?:\s+employed)?|(?:net\s+)?worth|assets?|liabilit(?:y|ies)|sales|revenues?|turnover|income|earnings|profits?|ebitda?r?|ebit|pat|pbt|cfo|ffo|fcf|cash(?:\s+flows?)?|costs?|expenses?|expenditure|opex|capex|depreciation|interest|price|book|value|ev|gdp|receivables|payables|inventor(?:y|ies)|provisions?|npas?|npls?|capitali[sz]ation|bill"
    };
}
/// Scales in other languages, which need `languages.rs`.
macro_rules! foreign_scales {
    () => {
        r"(?:milliers|migliaia|milion[ei]|miliard[oi]|miles(?=\s+de\b)|mil(?=\s+mil)|millones|millón|billones|milhares|milhões|milhão|bilhões|tys\b\.?|tysi[ąaęe]c\w*|milion(?:y|ów)|miliard(?:y|ów)|tusen|miljoner|miljarder|millioner|milliarder|[tm]kr|mdkr|milj\b\.?|duizend|miljoen|miljard|tuhatta|miljoonaa|miljardia|[tmk](?:euro?|chf|sek|nok|dkk|usd)|(?:millions?|milliards?|billions?)(?=\s+(?:de\s|d['’]))|mill\b\.?|mia\b\.?|m[rd]?ds?\b\.?(?=\s?€))"
    };
}
/// A scale that is written with a currency, with either of them first: `TEUR`, `Mio. EUR`, `EUR m`.
macro_rules! unit_first {
    () => {
        concat!(r"(?:(?P<glued>[KkMm])\s?(?P<of>", codes!(), r"(?![A-Za-z])|€)|(?P<t>[Tt])\s?(?P<oft>(?:EUR|CHF|SEK|NOK|DKK|[Ee]uro)(?![A-Za-z])|€)|(?P<kr>(?:[MmTt]|Mn|mn|Md|md)kr)\b\.?|(?P<short>(?i:mio|mrd|tsd|mln)\b\.?)\s?(?P<ofshort>", codes!(), r"(?![A-Za-z])|(?i:euro)\b|", marks!(), r")|(?P<full>", short_scales!(), r"\b\.?|", full_scales!(), r"\b\.?)\s(?P<offull>", codes!(), r"(?![A-Za-z]))|(?P<cur>", codes!(), r"|", marks!(), r"|(?i:rs)\b\.?|(?i:euro)\b)(?:\s?(?P<scale>", short_scales!(), r"\b\.?|", full_scales!(), r"\b\.?)|(?P<letter>bn|[mkKM])(?![A-Za-z]))|(?P<code>", codes!(), r")\s(?P<capital>[MK])(?![A-Za-z]))")
    };
}

/// Words that make an amount a limit in French, German, Spanish, Italian, Portuguese, Dutch, the languages
/// of Scandinavia, Polish and Finnish.
macro_rules! limits_elsewhere {
    () => {
        concat!(
            r"(?:pas\s)?(?:plus|moins)\sd(?:e|es)|jusqu['’](?:à|aux?)|au\s(?:plus|maximum|minimum)|(?:sup|inf)érieure?s?\s(?:à|aux?)|(?:au|en)[-\s]dess(?:us|ous)\sd(?:e|es)|dépass\w*|excèd\w*|sous|à\spartir\sd(?:e|es)",
            r"|(?:nicht\s)?(?:mehr|weniger)\sals|über|unter|bis(?:\szu)?|mindestens|wenigstens|höchstens|maximal|(?:ober|unter)halb(?:\svon)?|über(?:steig|stieg|schreit|schritt)\w*|ab",
            r"|(?:no\s)?(?:más|menos)\s(?:de|que)|hasta|como\s(?:mínimo|máximo)|por\s(?:encima|debajo)\sde|(?:sup|inf)erior(?:es)?\sa|a\slo\ssumo|supera(?:n|r|ndo|ron)?|superó|a\spartir\sde",
            r"|(?:non\s)?(?:più|meno)\s(?:di|dei|degli)|oltre|fino\sa(?:i|gli)?|al\s(?:massimo|minimo)|(?:sup|inf)erior[ei]\sa(?:i|gli)?|sopra|sotto|superan?o|a\spartire\sda(?:i|gli)?",
            r"|(?:não\s)?(?:mais|menos)\s(?:d(?:e|os|as|o\sque)|que)|até|n?o\s(?:mínimo|máximo)|a(?:cima|baixo)\sd(?:e|os|as)|ao\smenos|exced\w*",
            r"|(?:niet\s)?(?:meer|minder)\sdan|tot(?:\s(?:wel|aan))?|ten\s(?:minste|hoogste)|minstens|maximaal|hoogstens|boven|onder|vanaf|overschr\w*",
            r"|(?:inte\s|ikke\s)?(?:mer|mere|mindre)\s(?:än|enn|end)|över|upp\still|opp?\stil|opptil|inntil|mind?st|högst|høyst|højst|som\s(?:mest|minst)|maximalt|maksimalt|över?stig\w*|overstig\w*",
            r"|ponad|powyżej|poniżej|co\snaj(?:mniej|wyżej)|(?:nie\s)?(?:więcej|mniej)\sniż|przynajmniej|maksymalnie|minimalnie|najwyżej|przekracza\w*|od",
            r"|yli|alle|enintään|vähintään|korkeintaan|jopa|ylittä\w*",
            r"|(?:zwischen|entre|tra|tussen|mellan|mellom|mellem|między|pomiędzy)",
            r"|(?:zwischen|entre|tra|fra|tussen|mellan|mellom|mellem|między|pomiędzy)\s[0-9][0-9.,]*(?:\s?[%€]|\s[^\W\d_]+\.?){0,3}\s(?:und|et|y|e|en|och|og|a|i)",
            r"|(?<![0-9.,])(?!(?:19|20)[0-9]{2}\s)[0-9][0-9.,]*\s(?:bis|à|tot|till?)|[0-9][0-9.,]*\s?%\sbis",
            r"|(?:de|da|dai|dal|del|van|von|från|fra|od)\s[0-9][0-9.,]*\s(?:a|al|ai|à|do)",
        )
    };
}
/// "About" in the same languages.
macro_rules! abouts_elsewhere {
    () => {
        concat!(
            r"environ|près\sd(?:e|es)|quelques?|autour\sd(?:e|es)|(?:de\s)?l['’]ordre\sd(?:e|es)|aux\salentours\sd(?:e|es)|à\speu\sprès|presque|approximativement",
            r"|rund|(?:in\s)?etwa|zirka|ungefähr|knapp|gut|fast|nahezu|annähernd|beinahe",
            r"|unos|unas|alrededor\sde|aproximadamente|cerca\sde|casi|en\storno\sa",
            r"|quasi|(?:in|at)torno\sa(?:i|gli)?|all['’]incirca|approssimativamente|pressoché",
            r"|quase|em\storno\sd(?:e|os|as)|por\svolta\sd(?:e|os|as)|perto\sd(?:e|os|as)|cerca\sd(?:os|as)",
            r"|ongeveer|bijna|rond(?:\sde)?|ruim|zo['’]n|om\sen\snabij",
            r"|cirka|ungefär|omkring|nästan|närmare|drygt|knappt|omtrent|rundt|nesten|om\slag|nær|næsten|godt|knap",
            r"|około|ok\.|blisko|prawie|niemal|niespełna|w\sprzybliżeniu|mniej\swięcej",
            r"|noin|lähes|melkein|n\.",
        )
    };
}
/// "Loss" in the same languages.
macro_rules! losses_elsewhere {
    () => {
        concat!(
            r"(?:netto|jahres)?(?:verlust(?:e|en|es|s)?|fehlbeträge?|fehlbetrag(?:s|es)?)|pertes?|déficits?",
            r"|pérdidas?|perdit[ae]|disavanz[oi]|prejuízos?|perdas?|(?:netto)?(?:verlies|verliezen|tekort)",
            r"|förlust(?:er|en)?|(?:netto)?underskudd?(?:et)?|nettotap|tapet|nettotab|tabet|strat[aęy](?!\s(?:of|fees?|titles?|lev|manage|corp|plan))|tappio\w*",
        )
    };
}

/// Words after "loss for" and the like, up to those that begin to speak of something else.
macro_rules! still_the_loss {
    () => {
        r"\s(?!(?:as|while|when|whereas|but|which|that|revenues?|sales(?!\sof)|turnover|profits?|cash(?!\sflow)|costs?)\b)[\w.'’-]+"
    };
}

macro_rules! moved {
    () => {
        r"(?:(?:widen|narrow|deepen|increas|decreas|improv|declin|doubl|tripl|quadrupl|halv|reduc|expand|jump|climb|surg|soar|balloon|contract|mount|dropp|slipp|spik|plung|tumbl|swell)\w*|r[io]sen?|rising|f[ae]ll(?:en|ing)?|gr[eo]w(?:n|ing)?|drop|shr[aiu]nk|cut|eas(?:ed|ing)|sank|swung|moved|went|up|down|stood|stayed|remain(?:s|ed)|held|flat|steady|stable|unchanged)(?:\s(?:slightly|further|again|back|\w+ly|year[\s-]o(?:n|ver)[\s-]year|yoy|y-o-y)){0,2}"
    };
}

/// "About", "more than" and the like, right before an amount.
macro_rules! about_so_much {
    () => {
        r"(?:\s(?:about|approximately|approx\.?|around|roughly|nearly|almost|over|under|just|only|some|as\smuch\sas|more\sthan|less\sthan|at\sleast|up\sto|between|an?|the|circa|ca\.?|c\.|rund|etwa|environ|mindestens|unos|quasi)){0,3}"
    };
}

// ---- the patterns --------------------------------------------------------------------------

pub static VOCAB_NAMED_PATTERNS: [(Pattern, &str); 15] = [
    (Pattern::search(r"(?i)\b(?:US|American)\s+dollars?\b"), r"USD"),
    (Pattern::search(r"(?i)\bCanadian\s+dollars?\b"), r"CAD"),
    (Pattern::search(r"(?i)\bAustralian\s+dollars?\b"), r"AUD"),
    (Pattern::search(r"(?i)\bSingapore\s+dollars?\b"), r"SGD"),
    (Pattern::search(r"(?i)\bHong\s+Kong\s+dollars?\b"), r"HKD"),
    (Pattern::search(r"(?i)\bNew\s+Zealand\s+dollars?\b"), r"NZD"),
    (Pattern::search(r"(?i)\bIndian\s+rupees?\b"), r"INR"),
    (Pattern::search(r"(?i)\bPakistani?\s+rupees?\b"), r"PKR"),
    (Pattern::search(r"(?i)\bNepal(?:ese|i)\s+rupees?\b"), r"NPR"),
    (Pattern::search(r"(?i)\bSri\s+Lankan?\s+rupees?\b"), r"LKR"),
    (Pattern::search(r"(?i)\bpounds?\s+sterling\b"), r"GBP"),
    (Pattern::search(r"(?i)\b(?:New\s+)?Taiwan\s+dollars?\b"), r"TWD"),
    (Pattern::search(r"(?i)\b(?:South\s+)?Korean\s+won\b"), r"KRW"),
    (Pattern::search(r"(?i)\bof\s+won\b"), r"KRW"),
    (Pattern::search(r"(?i)\bSwiss\s+francs?\b"), r"CHF"),
];

pub static VOCAB_RAND: Pattern =
    Pattern::search(r"(?<![A-Za-z])R(?=\s?'?(?:000|(?:[0-9][0-9.]*\s?)?(?:k|m|mn|bn|million|billion)\b|[0-9]{3}|[0-9]{1,3}[\s,.'][0-9]{2}))");

pub static VOCAB_TAUSEND: Pattern =
    Pattern::search(r"(?<![A-Za-z])T\s?(?=€|(?:EUR|CHF|[Ee]uro)\b)");

pub static VOCAB_UNIT_FIRST: Pattern =
    Pattern::search(concat!(r"(?<![A-Za-z0-9])", unit_first!(), r"\s{0,3}(?P<number>[-+(~]?\s?\.?[0-9](?:[0-9.,']|\s(?=[0-9]{3}(?![0-9])))*)"));

pub static VOCAB_GLUED_AFTER: Pattern =
    Pattern::search(concat!(r"(?<=[0-9])\s?([KkMm])(", codes!(), r")(?![A-Za-z])"));

pub static VOCAB_OTHER_END: Pattern =
    Pattern::here(r"\s*(?:-|to|and)\s*[0-9][0-9.,']*(?=\)?$)");

pub static LANGUAGES_FIRST: [(Pattern, &str); 5] = [
    (Pattern::search(r"(?i)\bmillions\s+(?:de\b|d'(?=[\w€$£]))|(?<=\ben\s)millions\b|(?<=\ben\s)M(?=\s?€)"), r" mio "),
    (Pattern::search(r"(?i)\b(?:milliards?|mds?\.?|mrds?\.?)\s+(?:de\b|d'(?=[\w€$£]))"), r" mrd "),
    (Pattern::search(r"(?i)\bbillions?\s+d'(?=\w)"), r" billions de "),
    (Pattern::search(r"(?i)(?<=\ben\s)K(?=\s?€)"), r" tsd "),
    (Pattern::search(r"(?i)(€|\beuro)\s*/\s*(?=(?:migliaia|milioni|miliardi)\b)"), r"\1 "),
];

pub static LANGUAGES_CURRENCIES: [(Pattern, &str); 9] = [
    (Pattern::search(r"(?i)\b(?:d')?euro(?:s|a|n|t|ja|ina|issa|'s)?\b"), r" EUR "),
    (Pattern::search(r"(?i)\bz[łl]ot(?:y|e|ych|ego)\b|(?<!\w)zł\b\.?"), r" PLN "),
    (Pattern::search(r"(?i)\bnorske\s+kroner\b"), r" NOK "),
    (Pattern::search(r"(?i)\bdanske\s+kroner\b"), r" DKK "),
    (Pattern::search(r"(?i)\b(?:svenska\s+)?kronor\b"), r" SEK "),
    (Pattern::search(r"(?i)\bdollars?\s+am[ée]ricains?\b|\bd[óo]lares\s+(?:estadounidenses|(?:norte-?)?americanos)\b|\bdollari\s+(?:statunitensi|americani)\b|\bUS-Dollar\b|\bamerikanske\s+dollar\b|\bdolar[óo]w\s+ameryka[ńn]skich\b"), r" USD "),
    (Pattern::search(r"(?i)\bd[óo]lares\b|\bdollari\b|\bdolar[óo]w\b"), r" dollars "),
    (Pattern::search(r"(?i)\bfrancs\s+suisses\b|\bfranchi\s+svizzeri\b|\bfrancos\s+suizos\b|\bschweizer\s+franken\b"), r" CHF "),
    (Pattern::search(r"(?i)\blivres\s+sterling\b|\bsterline\b|\blibras\s+esterlinas\b"), r" GBP "),
];

pub static LANGUAGES_SCALES: [(Pattern, &str); 22] = [
    (Pattern::search(r"(?i)\bmil(?:es\s+de)?\s+millones(?:\s+de\b)?|\bmil(?:hares\s+de)?\s+milh[õo]es(?:\s+de\b)?"), r" mrd "),
    (Pattern::search(r"(?i)\b(?:milliers|milhares|migliaia)\b(?:\s+d(?:e|i)\b|\s+d')?"), r" tsd "),
    (Pattern::search(r"(?i)\bmiles\s+de\b|(?<=\ben\s)miles\b|\bmiles(?=\s+(?:€|euros?\b|EUR\b))"), r" tsd "),
    (Pattern::search(r"(?i)\bR\$\s?mil\b(?!\s+milh)|\bmil\s+(?:reais\b|R\$)|\bBRL\s+mil\b"), r" BRL tsd "),
    (Pattern::search(r"(?i)\btys\b\.?|\btysi[ąaęe]c\w*"), r" tsd "),
    (Pattern::search(r"(?i)\b(?:tusen(?:tals?)?|tusinde?r?|duizend(?:en|tallen)?|tausende?n?)\b"), r" tsd "),
    (Pattern::search(r"(?i)\btuha(?:tta|nsia|nsina|nsissa)\b"), r" tsd "),
    (Pattern::search(r"(?i)\b(?:tkr|kkr)\b\.?"), r" tsd kr "),
    (Pattern::search(r"(?i)(?<!')\bt\.?\s?(?=(?:SEK|NOK|DKK|kr)\b)|(?<!')\bt\.?(?=€|(?:EUR|CHF)\b)"), r" tsd "),
    (Pattern::search(r"(?i)\b(SEK|NOK|DKK)\s?t\b\.?"), r" \1 tsd "),
    (Pattern::search(r"(?i)\b(?:milion[ie]|millones|millón|milh[õo]es|milh[ãa]o)\b(?:\s+d[ei]\b)?"), r" mio "),
    (Pattern::search(r"(?i)\bmilion(?:y|[óo]w|ach|a)\b"), r" mio "),
    (Pattern::search(r"(?i)\b(?:miljoner|miljon|millioner|miljoen(?:en)?|miljoon(?:aa|ina|issa|at)|milj)\b\.?"), r" mio "),
    (Pattern::search(r"(?i)\b(?:mkr|mnkr)\b\.?"), r" mio kr "),
    (Pattern::search(concat!(r"(?i)\bmill\b\.?\s?(?=", nordic_or_euro!(), r")")), r" mio "),
    (Pattern::search(concat!(r"(?i)(", nordic_or_euro!(), r"(?:\s?[0-9][0-9.,\s]*)?)\s?mill\b\.?")), r"\1 mio "),
    (Pattern::search(r"(?i)\b(?:miliard[io]|bilh[õo]es|bilh[ãa]o)\b(?:\s+d[ei]\b)?"), r" mrd "),
    (Pattern::search(r"(?i)\b(?:miliard(?:y|[óo]w|ach|a)|miljard(?:er|en|ia|eina|eissa)?|milliarder)\b"), r" mrd "),
    (Pattern::search(r"(?i)\bmdr?\s?kr\b\.?"), r" mrd kr "),
    (Pattern::search(r"(?i)\b(?:mds?|mrds?)\b\.?\s?(?=€|EUR\b)"), r" mrd "),
    (Pattern::search(concat!(r"(?i)\bmia\b\.?\s?(?=", nordic_or_euro!(), r")")), r" mrd "),
    (Pattern::search(concat!(r"(?i)(", nordic_or_euro!(), r"(?:\s?[0-9][0-9.,\s]*)?)\s?mia\b\.?")), r"\1 mrd "),
];

pub static LANGUAGES_HEADER: [(Pattern, &str); 7] = [
    (Pattern::search(concat!(r"(?i)(", header_money!(), r")\s?/\s?'?(?:000|1[.\s]?000)(?=\s*(?:[)\],;:|]|$))")), r"\1 '000"),
    (Pattern::search(concat!(r"(?i)(?:\bx|×)\s?(", header_money!(), r")\s?1\s+(?=(?:tsd|mio|mrd|mln)\b)")), r"\1 "),
    (Pattern::search(concat!(r"(?i)(?:\bx|×)\s?(", header_money!(), r")?\s?1[.\s]?000(?![0-9.,]|\s[0-9])")), r" \1 x1000 "),
    (Pattern::search(concat!(r"(?i)\b(?:in|i|en|em|w)\s+(", header_money!(), r")?\s?1[.\s]000\s?(", header_money!(), r")?(?=\s*(?:[)\],;:|]|$))")), r" \1 x1000 \2 "),
    (Pattern::search(r"(?i)(?<![0-9.,])(?<![0-9]\s)1[.\s]000(?![0-9.,]|\s[0-9])"), r"1000"),
    (Pattern::search(r"(?i)\bsauf\s+(?:indication|mention|si\b)|\bsalvo\s+(?:indica|diversa|dove|ove|se\b|que\b|quando)|\b(?:se|ove|dove)\s+non\s+(?:altrimenti|diversamente)\b|\bo\s+ile\s+nie\b|\bchyba\s+[żz]e\b|\b(?:sofern|soweit|wenn)\s+nicht\b|\bom\s+(?:inte|ej)\s+annat\b|\bd[äa]r\s+(?:inte|inget|ej)\s+annat\b|\b(?:hvis|om|dersom)\s+ikke\s+an(?:net|det)\b|\bmed\s?mindre\s+an(?:net|det)\b|\btenzij\b|\bellei\s+toisin\b"), r" unless "),
    (Pattern::search(r"(?i)\bsauf\b|\bhors\b|\bexcept[ée]\b|\b[àa]\s+l'exception\s+d(?:e|es|u)\b|\b(?:salvo|eccetto|tranne|excepto|exceto)\b|\bad\s+eccezione\s+d\w+|\bcon\s+excepci[óo]n\s+de\b|\bcom\s+exce[çc][ãa]o\s+d\w+|\bz\s+wyj[ąa]tkiem\b|\bopr[óo]cz\b|\bau(?:ß|ss)er\b|\bausgenommen\b|\bmit\s+ausnahme\b|\b(?:utom|f[öo]rutom|unntatt|undtagen|behalve|uitgezonderd|paitsi)\b|\bmed\s+(?:undantag|unntak|undtagelse)\s+(?:av|f[öo]r|af)\b|\bbortset\s+fra\b|\bmet\s+uitzondering\s+van\b"), r" except "),
];

pub static LANGUAGES_ROWS: [(Pattern, &str); 5] = [
    (Pattern::search(r"(?i)\bpar\s+actions?\b|\bper\s+azion[ei]\b|\bpor\s+acci[óo]n\b|\bpor\s+a[çc]{1,2}[ãa]o\b|\bna\s+(?:(?:1|jedn[ąa])\s+)?akcj[ęea]\b|\b(?:per|pr\.?|je|pro)\s+(?:a?ktie|aksje)n?\b|\bper\s+(?:gewoon\s+)?aandeel\b|\bosaketta\s+kohti\b|\bosakekohtai\w+|/\s?(?:osake|aktie|aksje|action|azione|acci[óo]n|a[çc]{1,2}[ãa]o|akcj[ęea]|aandeel)\b"), r" per share "),
    (Pattern::search(r"(?i)\bnombre\s+(?:\w+\s+){0,2}d(?:e|es)?\b'?|\bn[úu]mero\s+(?:\w+\s+){0,2}d\w+\b|\bliczb\w+|\bantall?(?:et)?\b|\banzahl\b|\baantal\b|\blukum[äa][äa]r[äa]\b|\bosakkeiden\s+\w*m[äa][äa]r[äa]\w*"), r" number of "),
    (Pattern::search(r"(?i)\bnumber\s+of\s+(?:\w+\s+){0,3}?(?:actions?|azioni|acciones|a[çc]{1,2}[õo]es|akcji|aktier|aksjer|aktien|aandelen)\b"), r" number of shares "),
    (Pattern::search(r"(?i)^\W*(?:taux|tasso|tasa|taxa\s+d[eo]|stopa|zinssatz|steuersatz|skattesats|rentesats|korkoprosentti)\b.*"), r"percentage"),
    (Pattern::search(r"(?i)^\W*(?:effectifs?|dipendenti|empleados|empregados|colaboradores|zatrudnienie|anst[äa]llda|ansatte|medarbejdere|mitarbeiter|medewerkers|werknemers)\b(?:\s+(?:moyen|medio|m[ée]dio|total[ei]?|tot))?\W*$"), r"employees"),
];

pub static LANGUAGES_DILUTED: Pattern =
    Pattern::search(r"(?i)^\W*(?:(?:r[ée]sultat\s+)?de\s+base|podstawow[yae]|zwyk[łl][yae])\W*$|\bdilu[ée]e?s?\b|\bdilui?t[oaie]\b|\bdilu[íi]d[oa]s?\b|\brozwodnion\w+|\b(?:un)?verw[äa]ssert\w*|\bverwaterd\w*|\butsp[äa]dning\b|\b(?:udvandet|utvannet)\b|\blaimen(?:nettu|tamaton|nusvaikutu)\w*");

pub static NUMBERS_SPACED: Pattern =
    Pattern::search(r"(?<![0-9.,'])(?P<whole>[1-9][0-9]{0,2}(?P<gap>['\u00a0\u202f\u2009 ])[0-9]{3}(?:(?P=gap)[0-9]{3})*)(?:(?P<mark>[.,])(?P<rest>[0-9]+))?(?![0-9]|[.,' ][0-9])");

pub static NUMBERS_MARK_BEFORE: Pattern =
    Pattern::search(concat!(r"(?:", marks!(), r"|[A-Za-z]+\.?)\s?$"));

pub static ROWS_PER_SHARE: Pattern =
    Pattern::search(r"(?i)/\s?share\b|\bper[\s-]+(?:[\w.]+[\s-]+){0,3}?(?:shares?|units?|ads|adrs?)\b|\b(?:EPS|DPS|EPU)\b");

pub static ROWS_UNDER_HEADING: Pattern =
    Pattern::whole(r"(?i)\W*(?:basic|diluted)(?:\W+(?:and|&)?\W*diluted)?\W*(?:(?:net|earnings|income|loss|profit|and|from|continuing|discontinued|operations|total)\W*)*");

pub static ROWS_ABOUT: Pattern =
    Pattern::search(r"(?i)\s*\([^()]*[0-9][^()]*\b(?:par|shares?)\b[^()]*(?:\)|$)|\s*\([^()]*\b(?:par|shares?)\b[^()]*[0-9][^()]*(?:\)|$)|[\s,]*(?:\b(?:at|of)\s+)?\(?[$€£₹]\s?[0-9][0-9.,]*\)?\s*/?\s*per\s+(?:\w+\s+){0,3}shares?\b|\s*\bin\s+excess\s+of\s+(?:par|stated)(?:\s+value)?\b");

pub static ROWS_STOCK: Pattern =
    Pattern::whole(r"(?i)(?>(?P<item>.*?\b(?:stock|capital|surplus|(?:common|ordinary|preferred|preference|equity)\s+shares)\b[^,:;(]*?)(?:[,:;(]|\s-|-\s))[\s-]*(?=.*(?:[$€£₹]\s?[0-9.]|\bpar\b|[0-9]\s+(?:\w+\s+){0,3}shares?\b))(?=.*(?:\bpar\b|[0-9]\s+(?:\w+\s+){0,3}shares?\b|\bauthori[sz]ed\b.*[0-9]{3})).*");

pub static ROWS_COUNTS_GIVEN: Pattern =
    Pattern::whole(r"(?i)\W*shares\b[^:]{0,20}:.*[0-9]{1,3}(?:,[0-9]{3}){2}.*");

pub static ROWS_USED_FOR: Pattern =
    Pattern::search(r"(?i)\s+(?:used\b|for\s+(?:the\s+)?(?:basic|diluted|comput|calculat|purpose|per[\s-])).*\b(?:per[\s-]+(?:\w+\s+){0,2}shares?|EPS)\b.*");

pub static ROWS_FOOTNOTE: Pattern =
    Pattern::search(r"(?i)(?:\s*\((?!(?:x|mt|kt|kg|km|lb|oz|gb|tb|mw|gw|kw|kl|m2|no)\))[a-z0-9]{1,2}\))+$|(?<=[a-z])[0-9¹²³]{1,2}$");

pub static ROWS_OWN_SCALE: Pattern =
    Pattern::search(r"(?i)[(\[]([^()\[\]]*(?:\bin\b|000|\b(?:thousand|million|billion|lakh|crore)s?\b|\b(?:tsd|mio|mrd)\b)[^()\[\]]*)[)\]]|\b(in\s+(?:thousands|millions|billions|lakhs|crores?))\W*$");

pub static ROWS_SHARES: Pattern =
    Pattern::search(r"(?i)(?<!per )(?<!per-)\b(?:shares?|share counts?)\b");

pub static ROWS_SHARE_COUNT: Pattern =
    Pattern::search(r"(?i)\bshares?\b.*\b(?:outstanding|count)\b|\b(?:number|no\.?|nos\.?)\s+of\b|\bweighted\b.*\bshares?\b|^\W*(?:basic|diluted)?\s*shares?\W*$");

pub static ROWS_SHARE_MONEY: Pattern =
    Pattern::search(r"(?i)\b(?:capital|premium|proceeds|purchases?|repurchases?|buy-?\s?backs?|payments?|value|application|cost|price|equity|based|compensation|expenses?|reserves?|issue of|(?:profits?|loss(?:es)?|income))\b");

pub static ROWS_NOT_MONEY: Pattern =
    Pattern::search(r"(?i)\bratios?\b|\bpercentages?\b|(?<![0-9])(?<![0-9]\s)%|^\W*[0-9.,\s-]+%\W*$|\b(?:number|no\.|nos\.)\s+of\b|(?<!at )\b(?:face|par|nominal)\s+value\b|\bgrowth\W*$|\bgrowth\s+(?:rate|yoy|y-o-y|\()|\b(?:operating|profit|ebitda?|ebit|net|interest|pat|pbt)\s+margins?\b|\bpay-?\s?out\W*$|(?<!insurance )\bcover\W*$|\bgearing\b|\badequacy\b|\bturns\W*$|\b(?:interest|credit)\s+spreads?\b|\bcost\s+of\s+(?:capital|equity|debt)\W*$|\b(?:share|strike|exercise)\s+price\W*$|\bas\s+a\s+(?:share|proportion|multiple)\s+of\b|\b(?:efficiency|productivity|density|payback)\W*$|\bdays\s+on\s+hand\b|(?:\bx|×|\btimes)\s+ebitda\b|\baverage\b.*\b(?:life|maturity|tenor|tenure|age|duration)\b|\((?:years|months)\)|\((?:in\s+)?(?:(?:thousands?|millions?|mn|k|'?000s?)\s+(?:of\s+)?)?(?:metric\s+)?(?:tonnes?|tons?|mt|kt|mtpa|kgs?|lbs?|ounces|oz|[kmgt]wh?|lit(?:re|er)s|kl|barrels|bbls?|m*boe|mmbtu|[bm]cf|kms?|miles|met(?:re|er)s|sq\.?\s?(?:ft|feet|m|km|miles?)\.?|square\s+\w+|sq(?:m|ft)|m2|acres|hectares|units?|nos?\.?|numbers?|hours|hrs|persons|people|employees|headcount|shares|pieces|pcs|mbps|gb|tb|teus?)\)|\((?-i:[A-Z]{3})\s?/\s?(?-i:[A-Z]{3})\)|\byields?\W*$|\b(?:roe|roce|roi|roa|roic|ronw|irr|cagr|crar|nim)\b|(?<!expected )\breturn\s+on\s+(?!(?:the\s+)?(?:plans?\b|schemes?\b))|\brates?\s+of\s+(?:return|interest|inflation|(?:\w+\s+)?increases?)\b|^\W*prices?\W*$|\b(?:inventory|stock|debtors?|receivables?|creditors?|payables?|assets?|capital)\s+turnover\b|(?<!as )\bper\s+(?:user|customer|subscriber|member|employee|fte|head|capita|store|room|day|month|sq|square|tonne|ton|kg|mt|barrel)\b|\bscore\W*$|^(?!.*\b(?:at|effects?|impact|subject|different)\b).*\brate\W*$|\b(?:rating|leverage|coverage|multiple|multiplier|(?:capacity|asset)\s+utili[sz]ation|attrition|churn)\W*$|\b(?:employee|staff|personnel|labou?r|workforce|talent)\s+turnover\b|\bmarket\s+share\b|\bp/e\b|\bev\s?/|\bin\s+times\b|\((?:x|times|bps|days)\)|\bbps\W*$|^\W*days\b|(?<![0-9])(?<![0-9]\s)\bdays\W*$|\bconversion\s+cycle\b");

pub static ROWS_RATIO: Pattern =
    Pattern::whole(concat!(r"(?i)\W*(?:", kinds_of_figure!(), r"\s+)*(?P<above>", figures!(), r")\s*(?:/|:|÷|\bover\b|\bto\b|\bvs\.?|\bversus\b|\bdivided\s+by\b)\s*(?:", kinds_of_figure!(), r"\s+)*(?P<below>", figures!(), r")(?:\s+before\s+(?:interest|tax)\b.*)?\W*(?:\([^)]*\)\W*)?"));

pub static ROWS_TO_FIGURE: Pattern =
    Pattern::whole(concat!(r"(?i)(?P<above>.*\w.*)\bto\s+(?:", kinds_of_figure!(), r"\s+)*(?P<below>", figures!(), r")(?:\s+before\s+(?:interest|tax)\b.*)?\W*(?:\([^)]*\)\W*)?"));

pub static ROWS_SPLIT: Pattern =
    Pattern::whole(concat!(r"(?i).*\w\s*(?:/|÷|\bover\b|\bto\b|\bvs\.?|\bversus\b|\bdivided\s+by\b)\s*(?:", kinds_of_figure!(), r"\s+)*(?P<below>", figures!(), r")(?:\s+before\s+(?:interest|tax)\b.*)?\W*(?:\([^)]*\)\W*)?"));

pub static ROWS_MOVES: Pattern =
    Pattern::search(r"(?i)\b(?:trans?fer|re-?class|adjust|reconcil|attribut|relat|pa(?:y|id)|due|add|charge|credited|debited|allocat|appropriat|contribut|carried|taken|recogni|conver|writ|movement|exposure|distribut|return|capitali[sz]ed|mov|revers|given|made|brought|apportion|assign|subject|equal|amorti|accret|accru|up|prior|respect|access|right|loss(?:es)?\s+due)");

pub static ROWS_PAIR: Pattern =
    Pattern::whole(r"(?i)\W*(?:debt[\s-]+equity|loan[\s-]+deposit|credit[\s-]+deposit|cost-income|price-earnings|price-(?:to-)?book)\W*");

pub static ROWS_DOUBTFUL: Pattern =
    Pattern::search(r"(?i)\b(?:stocks?|shares?|warrants?|options?|units?|awards?|rsus?|ads|adss|adrs?)\b.*\b(?:outstanding|authori[sz]ed)\b|\b(?:stock|shares?)\b.*\bissued\W*$|^\W*(?:\w+\s+)?shares\b(?!\s+(?:capital|premium))|^\W*(?:(?:total|net|gross|new|active|average|other)\s+)+(?:accounts|transactions|additions)\W*$|(?<!\bpurchase )(?<!\btransaction )\b(?:prices?|terms?)\W*$|^(?!.*\b(?:from|to|of|for|by|with|due|on)\b).*\b(?:areas?|counts?|headcounts?|capacity|tonnage|weights?|hours?|holders?|payers|collectors|stores|sites|locations|branches|outlets|index|indices|rank(?:ing)?s?|earners|employees|customers|subscribers|members|units|volumes?|quantity|quantities|points|years?|dates?|codes?)\W*(?:\([^)]*\)\W*)?$|\bmargins?\b(?!\s+(?:money|deposits?|with|accounts?|calls?|loans?))|\bspreads?\W*$|\bcost\s+of\s+(?:funds|borrowings?|deposits)\W*$|\bcover\W*$|\bnp[al]s?\b|\b(?:change|increase|decrease|variance|conversion|yoy|y-o-y|qoq)\W*$|\b(?:yoy|qoq|vs|versus|average|profitability)\b|\beffective\s+interest\W*$|\breturn\s+on\b|\brates?\W*$|\b(?:occupancy|utili[sz]ation)\W*$|\bper\s?cent\b|^\W*(?:balance\s+)?(?:outstanding(?=\W*$|\W+(?:at|as|on|beginning|end)\b)|granted|vested|(?:un|non-?)vested|exercis|forfeited|cancel)|\b(?:mix|burden|incidence|intensity|penetration)\W*$|\b(?:revenue|sales|segment|profit)\s+share\W*$|\b(?:unit|market|selling|issue|share|strike|exercise)\b.*\bprices?\b|(?<!as )\bper\s+(?!the\b|last\b|our\b|books?\b|notes?\b|schedule|annexure|audited|accounts?\b|statement|balance|financial|ind\b|ifrs|gaap|law\b|annum\b)[a-z]");

pub static ROWS_COUNTED: Pattern =
    Pattern::whole(r"(?i)\W*(?:(?:total|average|active|new|permanent|contract|temporary|registered|paying|unique|full|part|time|our|sales|production)[\s-]+)*(?:head\s?counts?|employees|staff|workforce|workers|ftes?|people|customers|clients|users|subscribers|members|patients|students|visitors|passengers|shops|branches|outlets|countries|rooms|beds|orders|shipments|visits|downloads|volumes?|quantity|quantities|units|tonnes|tons|tonnage|barrels|litres|liters|kg|mw|mwh|gwh|kwh|acres|hectares)(?:\s+(?:sold|served|added|produced|shipped|(?:as\s+)?at\b.*|\(.*))?\W*");

pub static ROWS_MONEY: Pattern =
    Pattern::search(r"(?i)\b(?:accounts?|accru\w*|accumulated|acqui\w*|addition\w*|adjust\w*|advances?|allowances?|amorti[sz]\w*|amounts?|appropriat\w*|assets?|associates?|balances?|banks?|benefits?|bills?|block|bonds?|bonus\w*|borrow\w*|budget|building\w*|businesse?s?|capex|capital\w*|cash|cfo|charge[sd]?|claims?|closing|collect\w*|commissions?|commitments?|compensation|comprehensive|consideration|consum\w*|conting\w*|contributions?|conversion|costs?|credit\w*|currency|current|debentures?|debit\w*|debts?|debtors?|deduct\w*|deferred|deficit|delet\w*|depletion|deposits?|depreciat\w*|derivatives?|discount\w*|disburs\w*|disposals?|dispose\w*|disputed|dividends?|donations?|due|dues|dut(?:y|ies)|earnings|ebit|ebitda?|elimination\w*|equity|equipment|exceptional|exchange|expen[ds]\w*|expenses?|fees?|financ\w*|fixtures|funds?|funding|furniture|gains?|goods|goodwill|grants?|gross|gst|guarantees?|hedg\w*|impair\w*|income|inflows?|instruments?|insurance|intangibles?|interests?|inventor\w*|invest\w*|joint ventures?|land|lease\w*|lend\w*|lev(?:y|ies)|liabilit\w*|liquid\w*|loans?|loss|losses|machinery|materials?|money|mortgages?|net|non.current|obligations?|opening|other|others|outflows?|outstanding|overdrafts?|overheads?|owners|paid|pat|pay\w*|pbt|pensions?|plant|premiums?|prepa\w+|prices?|proceeds|products?|profits?|property|provi\w+|purchas\w*|rates and taxes|real estate|receipts?|receiv\w*|reclass\w*|recogni[sz]\w*|refunds?|re-?measure\w*|remuneration|rent\w*|repa\w+|reserves?|revaluation|revenues?|right.of.use|royalt\w*|salar(?:y|ies)|sales?|savings|secur\w*|segments?|services|settle\w*|spares|spend\w*|sub-?total|stocks?|subsid\w*|surplus|swaps?|tax|taxes|taxation|tds|total|trade|transactions?|transfer\w*|translation|turnover|unallocated|unsecured|value|vat|vehicles|wages|warrants?|welfare|work.in.progress|worth|write|written)\b");

pub static ROWS_TAXES: Pattern =
    Pattern::search(r"(?i)\b(?:gst|vat|hst|pst|tds|tax(?:es)?|cess|dut(?:y|ies)|lev(?:y|ies)|excise)\b");

pub static ROWS_LEFT_OUT: Pattern =
    Pattern::search(r"(?i)\bper\b|\bshares?\b|\b(?:eps|dps|epu|kpis?|statistics|statistical|metrics|tonn?e?s?)\b|\boperational\b|\boperating data\b");

/// Words that rows of money have, and others too: "Total stores", "Net leasable area". They are enough
/// only if every word is one of these, as in "Other current" or "Land and buildings".
pub static ROWS_WEAK: Pattern =
    Pattern::whole(r"(?i)accounts?|acqui\w*|additions?|adjust\w*|associates?|balances?|banks?|block|building\w*|businesse?s?|capital\w*|closing|collect\w*|commitments?|consum\w*|conting\w*|contributions?|conversion|credit\w*|currency|current|delet\w*|derivatives?|discount\w*|disposals?|dispose\w*|disputed|due|dues|elimination\w*|equipment|exceptional|exchange|fixtures|funds?|furniture|goods|gross|hedg\w*|instruments?|insurance|interests?|lease\w*|liquid\w*|machinery|materials?|net|non.current|opening|other|others|outstanding|owners|plant|prices?|products?|property|purchas\w*|real estate|reclass\w*|recogni[sz]\w*|rent\w*|secured|security|segments?|services|spares|stocks?|subsid\w*|total|trade|transactions?|transfer\w*|translation|unallocated|unsecured|value|vehicles|warrants?|write|written");

/// What a row of money can be named after, beside the words above: "Cash dividends declared", "Tax credit
/// carryforwards". A row named after anything else is not sure to be money: "Sales reps", "Paid clicks".
pub static ROWS_HEADS: Pattern =
    Pattern::whole(r"(?i)administrati\w+|advertising|allocat\w+|arrears|bookings|carry-?(?:backs?|forwards?)|certificates?|contingenc\w+|declared|decreases?|development|distribut\w+|earned|engineering|facilit(?:y|ies)|flows?|forfeitures?|freight|fines?|generated|holdings|increases?|incurred|install?ments?|issuances?|leave|legal|maintenance|marketing|maturit(?:y|ies)|consisted|reconciliations?|[mb]illions?|mn|bn|mil|crores?|cr|la(?:kh|c)s?|needs|overruns?|penalt(?:y|ies)|personnel|plans?|portion|positions?|propert(?:y|ies)|raised|reallocations?|recognition|recover\w+|reductions?|reissuances?|repairs?|requirements?|research|restructuring|results?|retained|reversals?|schemes?|selling|shortfalls?|stakes?|subscriptions?|technology|training|travel|trusts?|(?:un-?)?(?:realized|spent)|utilities|waivers?|withh[eo]ld\w*|beteiligungen|commercial[ei]|courant\w*|immobili\w*|rücklagen?|\w*rahavirta");

/// Where the noun of a row's name ends: "Taxes | paid by employees".
pub static ROWS_HEAD_ENDS: Pattern =
    Pattern::search(r"(?i)\([^)]*\)?|\[[^\]]*\]?|(?<![\w-])(?:of|on|in|at|to|from|for|by|with|due|as|before|after|related|held|per|under|attributable|using|used|provided|including|excluding|during|over|less|not|that|which|than|upon|through|is|are|was|were|vom|von|vor|aus|de|des|du|d['’]|di|del\w*|da|do|dos|van|voor|av|för|til|fra)\b.*");

/// Between the parts of a name that each have a noun: "Research, development and related expenses".
pub static ROWS_PARTS: Pattern = Pattern::search(r"(?i)[,:;/&–—]|\s-\s|\b(?:and|or|und|et|y|e|en|och|og|i)\b");

/// Words that say nothing either way.
pub static ROWS_PLAIN: Pattern =
    Pattern::whole(r"(?i)[a-z]|[0-9].*|a?n?|the|and|or|of|on|in|at|to|from|for|by|with|within|as|per|not|its|all|any|less|more|than|after|before|through|under|over|other|one|part(?:y|ies)|related|equity|affiliates?|investees?|group|compan(?:y|ies)|parent|third|foreign|domestic|long|short|term|lived|use|right|assets?|common|ordinary|preferred|preference|treasury|general|legal|statutory|paid|unpaid|additional|carrying|book|fair|market|face|effects?|differences?|movements?|changes?|items?|components?|raw|finished|semi|work|progress|process|held|maturity|available|trading|resale|leasehold|freehold|improvements?|plants?|tools?|office|computers?|hardware|software|motor|customers?|suppliers?|vendors?|employees?|directors?|shareholders?|stockholders?|members?|minority|controlling|noncontrolling|non|continuing|discontinued|operations?|operating|activities|intercompany|intersegment|inter|intra|miscellaneous|sundry|various|remaining|beginning|end|year|period|recognized|excluding|including|exclusive|inclusive|ind|ifrs|gaap|notes?|see|restated|consolidated|standalone|january|february|march|april|may|june|july|august|september|october|november|december|jan|feb|mar|apr|jun|jul|aug|sept?|oct|nov|dec|ending|shares?|class|senior|euro|principal|corporate|contracts?|supplies|marketable|issuance|issue|issued|upon|exercise|options|awards|based|vesting|restricted|retired|stockholders|states?|municipal|aircraft|cost|settlements?|adjustments?|noncash|energy|transportation|working|books?|sheets?|prior|previous");

/// Columns beside the figures: "Notes", "Year", "Rank", "FY24 %".
pub static COLUMN_OTHER: Pattern =
    Pattern::search(r"(?i)^\W*(?:(?:fiscal|financial|calendar|reporting|sr\.?|serial|s\.?|line|row|page|item|account|ref\.?|invoice)\s*)?(?:years?|months?|quarters?|dates?|days?|notes?|refs?\.?|references?|rank(?:ing)?s?|no\.?|nos\.?|numbers?|#|codes?|ids?|pages?|lines?|index|scores?|counts?)(?:\s+(?:no|ref|number)s?\.?)?\W*$|\bmargins?\b(?!\s+(?:money|deposits?|with|accounts?|calls?|loans?))|%\W*$|^\W*%|\(\s*%");

/// Words of a column that say when or for whom its figures are.
pub static COLUMN_PLAIN: Pattern =
    Pattern::whole(r"(?i)[0-9].*|(?:fy|cy|q|h)e?[0-9]*[ae]?|years?|quarters?|half|halves|months?|weeks?|days?|periods?|ended|ending|end|as|at|of|on|to|from|for|the|and|in|first|second|third|fourth|two|three|six|nine|twelve|[ymq]td|[lt]tm|current|prior|previous|last|this|latest|actuals?|budget(?:ed)?|forecast|plan(?:ned)?|target|estimated?|estimates|restated|reported|audited|unaudited|amounts?|values?|totals?|balances?|figures?|consolidated|standalone|group|company|parent|column|january|february|march|april|may|june|july|august|september|october|november|december|jan|feb|mar|apr|jun|jul|aug|sept?|oct|nov|dec|all|except|per|share|data|usd?");

pub static ROWS_SHARES_SCALED: Pattern =
    Pattern::search(r"(?i)\bshares\b.*\bin\s+(?:thousands|millions|billions)");

pub static HEADER_FOREIGN: Pattern =
    Pattern::search(r"(?i)\b(?:billions?\s+de|en\s+billions?|bill[oó]n|billones|bili[aã]o|bili[oõ]es|biljoen|biljoner|biljon|billioner|bilion\w*|bilioni|(?:tsd|mio|mrd|centaines?|cent|dix|dizaines|centinaia|decine|cientos|cien|decenas|centenas|cem|dezenas|setk[ia]\w*|dziesi[ąa]t\w+|hundra|hundre|tio|zehn|hundert|honderd|tien|satoja|kymmeni[äa])\s+(?:d[ei]\s+)?(?:tsd|mio|mrd)|tis|tis[ií]c\w*|ezer|milli[oó]|milli[aá]|mili[oó]n\w*|mii\s+(?:de\s+)?(?:lei|ron|eur\w*)|milioane|miliarde|milijun\w*|milijon\w*|tisu[cć]\w*|tiso[cč]\w*|t[uū]kst\w*|milyon|milyar|bin\s+(?:tl|try)|\w+tausend|(?:honderd|tien)duizend\w*|(?:hundra|hundre|tio|ti)tusen\w*|ktkr|mila\s+euro|тыс\w*|тис|хил|млн|млрд|миллион\w*|миллиард\w*|χιλ\w*|εκατ\w*|δισ\w*)\b|[十百千万萬億亿兆]+\s*(?:円|元|日元|美元|港元|韩元|ドル|$|[)）])|[천만억]\s*원");

pub static HEADER_TOKEN: Pattern =
    Pattern::search(concat!(r"(?P<zeros>(?<![0-9])(?<![0-9][.,])'?\s?0{2,}(?:'?s\b)?(?![0-9]|[.,][0-9]))|(?P<times>(?:(?<![A-Za-z])x|[×*])\s?'?100+(?![0-9]|[.,][0-9])|(?<![0-9])(?<![0-9][.,])100+'?s\b|(?<=\bin\s)100+(?:'?s\b|(?=\s*(?:[);:,]|$))))|(?P<cur>", marks!(), r")|(?P<badcur>(?<![A-Za-z])[A-Z]{1,3}\$)|(?P<num>[0-9][0-9.,]*)|(?P<word>[A-Za-z]+\.?)|(?P<other>\S)"));

pub static HEADER_EXCEPT: Pattern =
    Pattern::search(r"(?i)\b(?:except(?:ing)?(?:\s+for)?|excluding|other\s+than)\b");

pub static HEADER_UNLESS: Pattern =
    Pattern::search(r"(?i)\b(?:unless|except\s+(?:where|when|as|if|otherwise))\b(?:(?!\bexcept|\bexcluding)[^),;|])*");

pub static HEADER_RESUMES: Pattern =
    Pattern::here(r"(?i)(?!.*\b(?:per|shares?|EPS)\b)\s*(?:(?:all\s+)?(?:amounts?|figures?)\s+(?:are\s+)?)?(?:in\b|[₹$€£]|(?:Rs|INR|USD|EUR|GBP|rupees|dollars)\b)");

pub static HEADER_SHARES_IN: Pattern =
    Pattern::search(r"(?i)[;,]?\s*(?:\band\s+)?(?:\bthe\s+)?(?:\bnumber\s+of\s+)?\b(?:common\s+|ordinary\s+)?shares(?:\s+(?:data|amounts?|are|is|stated|outstanding|which|reflected))*\s+in\s+(?:thousands|millions|billions)\b");

pub static HEADER_MARKERS: Pattern =
    Pattern::search(r"^\s*\(?[a-z]\)\s+(?=\w)|\([a-z]\)(?:\s*[-+/*x]\s*\([a-z]\))+");

pub static HEADER_ROUND: Pattern =
    Pattern::search(r"(?<![0-9])(?<![0-9][.,])(?:10{0,2}|0{2,3})(?:,0{2,3})+(?![0-9]|[.,][0-9])");

pub static HEADER_ROUND_SPACED: Pattern =
    Pattern::search(r"(?<![0-9])(?<![0-9][.,\s])(?:10{0,2}|000)(?:[\s'’]000)+(?![0-9]|[.,\s'’][0-9])");

pub static HEADER_PLURAL: Pattern =
    Pattern::search(r"(?i)(?<![\w&.'])(?:k|m|mm|mn|bn|cr)'s\b");

pub static HEADER_POWER: Pattern =
    Pattern::search(r"(?<![0-9.,])10\s?(?:\^|\*\*)\s?[0-9]|(?<![0-9.,])10[²³⁴-⁹]|(?<![A-Za-z0-9.,])(?:e|1[eE])[3-9]\b|(?<![0-9.,])0,000(?![0-9,])|(?<![0-9.,])000\.0");

pub static PARSE_NORDIC: Pattern =
    Pattern::search(r"(?i)(?:\b|[0-9])(?:NOK|SEK|DKK|ISK|kr)(?![A-Za-z])");

pub static FIND_RAND: Pattern =
    Pattern::here(r"(?<![A-Za-z])R(?=\s?'?(?:000|(?:[0-9][0-9.]*\s?)?(?:k|m|mn|bn|million|billion)\b|[0-9]{3}|[0-9]{1,3}[\s,.'][0-9]{2}))");

pub static FIND_BEFORE: Pattern =
    Pattern::search(concat!(r"(?:\bU\.\s?S\.\s?\$|\b(?:US|HK|NZ|NT)\s\$|", marks!(), r"|T€|(?<![A-Za-z])(?:[A-Z]{3,4}|[A-Z][A-Za-z]{0,3}\$|R[Ss]\.?|rs\.?|kr\.?|Kr\.?|RM|Rp|KSh|Ksh|R|usd|inr|eur|gbp|[Ee]uro))[^\S\n]{0,3}$"));

pub static FIND_EURO: Pattern =
    Pattern::here(r"[0-9][0-9 .,]*(?:[.,][0-9]{2}|[^\S\n]?(?i:thousand|million|billion|tsd|tausend|mio|mrd|mill?iarde))|(?!(?:19|20)[0-9]{2}(?![0-9]))[0-9]{3}");

pub static FIND_UNIT_BEFORE: Pattern =
    Pattern::search(concat!(r"(?<![A-Za-z0-9])", unit_first!(), r"[^\S\n]{0,3}$"));

pub static FIND_UNIT_NEXT: Pattern =
    Pattern::here(concat!(r"\s{0,3}(?<![A-Za-z0-9])", unit_first!(), r"[^\S\n]{0,3}[-−–(]?[0-9]"));

pub static FIND_ABOUT_AFTER: Pattern =
    Pattern::here(r"(?i)\s?\(?approx(?:imately)?\b\.?\)?|,?\s(?:or\s(?:so|thereabouts)|give\sor\stake|more\sor\sless)\b|\s(?:environ|circa|aproximadamente)\b(?!\s{1,3}[0-9€$£])");

pub static FIND_NAMED_AFTER: Pattern =
    Pattern::here(concat!(r"(?i)", gap!(), r"(?:U\.\s?S\.\s?dollars?|US-dollars?|(?:US|American)\s+dollars?|Canadian\s+dollars?|Australian\s+dollars?|Singapore\s+dollars?|Hong\s+Kong\s+dollars?|New\s+Zealand\s+dollars?|Indian\s+rupees?|Pakistani?\s+rupees?|Nepal(?:ese|i)\s+rupees?|Sri\s+Lankan?\s+rupees?|pounds?\s+sterling|(?:New\s+)?Taiwan\s+dollars?|(?:South\s+)?Korean\s+won|of\s+won|Swiss\s+francs?)\b"));

pub static FIND_FOREIGN: Pattern =
    Pattern::here(concat!(r"(?i)", gap!(), r"\b", foreign_scales!(), r"(?!\w)(?:\s(?:de|di)\b)?(?:\s", foreign_scales!(), r"(?!\w)(?:\s(?:de|di)\b)?)?(?:\s?(?:d['’]euros?|euros?|euroa|reais|kronor|kroner|kr|zł(?:otych)?|€|\$|dollars|dólares|dollari|EUR|NOK|SEK|DKK|PLN|USD)(?!\w))?"));

pub static FIND_PART: Pattern =
    Pattern::here(concat!(r"(?i)", gap!(), r"[0-9][0-9.,]*", gap!(), r"(crores?|cr|lakhs?|l|million|thousand|k)\b"));

pub static FIND_TWO_WORDS: Pattern =
    Pattern::here(concat!(r"(?i)", gap!(), r"(?:per\s+cent|basis\s+points?)\b"));

pub static FIND_APPROXIMATE: Pattern =
    Pattern::search(concat!(r"(?i)(?<!\w)(?:(?:approx\.?|approximately|about|around|roughly|nearly|almost|circa|ca\.?|some|close\sto|more\sor\sless|plus\sou\smoins|m[áa]s\so\smenos|mais\sou\smenos|pi[ùu]\so\smeno|(?:in|of)\sthe\s(?:region|order|neighbou?rhood)\sof|(?:", abouts_elsewhere!(), r")(?:\s(?:i|gli|le|los|las|os|as|les|die|den|de))?)\s{1,3}|(?:approx|ca|(?-i:c))\.\s{0,3}|(?-i:c))$"));

/// "Fast" is "almost" in German and "ok." is "about" in Polish, but not in "a fast 5%" and "that is ok. 5%".
pub static FIND_ENGLISH_FAST: Pattern =
    Pattern::search(r"(?i)(?:\b(?:an?|the|this|that|its|very|as|so|too|how)\sfast|(?:\b(?:is|are|was|were|be|all|looks?)|['’]s)\sok\.)\s{0,3}$");

/// "Negative €5 million". In French, Italian, Spanish and Portuguese "at least" ends in the same word.
pub static FIND_MINUS: Pattern =
    Pattern::search(r"(?i)(?<!\w)(?<!\bnon-)(\(negative\)|minus|negativ\w{0,2}|n[ée]gati(?:f|ve)s?|(?<!\bau )(?<!\bdu )(?<!\bou )moins|(?<!\bal )(?<!\blo )(?<!\bpelo )(?<!\bo )(?<!\bao )meno(?:s)?)\s{1,3}$");

/// "€5 million negative", and not "a €5 million negative impact".
pub static FIND_MINUS_AFTER: Pattern =
    Pattern::here(r"(?i)\s{1,3}\(?(negative)\)?(?=\s{0,3}(?:$|[.,;:!?)]|(?:and|or|in|for|from|at|on|by|with|after|before|versus|vs|compared|while|but|this|last|when)\b))");

/// "Plus or minus 5%", "±5%", "+/- 5%".
pub static FIND_EITHER_SIGN: Pattern =
    Pattern::search(r"(?i)(?:\bplus\s?(?:or|/|-|and)?\s?minus|±|\+\s?/?\s?[-−–])\s{0,3}$");

pub static FIND_LIMIT: Pattern =
    Pattern::search(concat!(r"(?i)(?<!\w)(over|above|under|below|exceed(?:s|ed|ing)?|beyond|up\s?to|at\s(?:least|most)|(?:(?:no|not)\s)?(?:more|less|fewer|greater|higher|lower)\sthan|(?:minimum|maximum|min\.?|max\.?)(?:\sof)?|in\sexcess\sof|(?:north|south|upwards?|sh(?:y|ort))\sof|(?:an?|the)\s(?:(?:overall|annual|maximum|total|upper|lower|hard)\s)?(?:cap|ceiling|floor|limit)\sof|as\s(?:much|little|high|low|many|few)\sas|capped\sat|limited\sto|within|au\smoins|(?:al|por\slo|pelo)\smenos|almeno|[<>≤≥]=?|(?:", limits_elsewhere!(), r")(?:\s(?:i|gli|le|los|las|os|as|les|die|den|de))?)\s{0,3}$"));

pub static FIND_LIMIT_AFTER: Pattern =
    Pattern::here(r"(?i)(?:\s?\+(?!\s?[0-9])|-plus\b|,?\s\(?(?:(?:or|and)\s(?:more|less|above|over|below|under|fewer|higher|lower|up|upwards?)|at\s(?:the\s)?(?:most|least)|max(?:imum)?|min(?:imum)?|tops|(?:ou|oder|o|of|eller|lub|tai)\s(?:plus|moins|mehr|weniger|más|menos|più|meno|mais|meer|minder|mere?|mindre|więcej|mniej|enemmän|vähemmän)|a[ul]\s(?:maximum|minimum|plus|moins|massimo|minimo)|(?:como|no)\s(?:máximo|mínimo)|höchstens|mindestens)\b)");

/// A part of each word that the patterns for losses begin with. A quick look for these spares most texts
/// the rest.
pub static FIND_LOSS_WORD: Pattern =
    Pattern::search(r"(?i)loss|lost|loses|losing|deficit|déficit|shortfall|negative|verl[iu]|fehlbetr|pert|pérdid|perdit|disavanz|prejuízo|perda|tekort|förlust|undersk|nettota|tape?t|tabet|strat|tappio");

/// "A loss of €5 million", "negative EBITDA of €5 million", "net loss narrowed sharply to €5 million".
pub static FIND_LOSS: Pattern =
    Pattern::search(concat!(r"(?i)(?<![\w-])(?<!\bjob )(?<!\bweight )(?<!\bheat )((?:loss(?:es)?(?:\s(?:per|for|at|in|from|before|after|attributable|on|during|to|excluding|including)(?:", still_the_loss!(), r"){1,6}?)?|deficits?|shortfalls?|lost|los(?:es|ing)|negative\s[\w'’&-]+(?:", still_the_loss!(), r"){0,3}?)(?:\s\([^()]{1,30}\))?(?:[,:]|(?:,?\s(?:(?:is|are|was|were)\s(?:expected|forecast|projected|likely|set|estimated)\sto\s(?:be|reach|hit)|of|was|were|is|are|at|totall?(?:ing|ed)|amount(?:ing|ed)\sto|came\s(?:in\sat|to)|reached|hit|to|from)|(?:\s(?:also|then|again|since|already|now|expected\sto|forecast\sto|likely\sto|set\sto|has|have|had|was|were|been|is|are|be|will|would|could|further|more\sthan|less\sthan|nearly|almost|\w+ly)){0,4}\s", moved!(), r"(?:\s(?:to|from|by|at))?))?|(?:", losses_elsewhere!(), r")(?:\s[^\W\d_]+(?:['’][^\W\d_]+)?){0,3})", about_so_much!(), r"\s{0,3}\(?$"));

/// Of what `FIND_LOSS` found: "net loss widened by €5 million", which is no loss of €5 million.
pub static FIND_LOSS_MOVED_BY: Pattern =
    Pattern::search(concat!(r"(?i)\s(?:by|", moved!(), r")$"));

/// Between two amounts, of which the second is a loss if the first is: "from €9 million to
/// €5 million", "€5 million, compared with €9 million", "€5 million (2023: €9 million)".
pub static FIND_LOSS_GOES_ON: Pattern =
    Pattern::whole(concat!(r"(?i)\)?(?:(?:,?\s(?:in|for|during|at|on|over|a|the|this|last|prior|previous|fiscal|financial|full|year|years|quarter|half|first|second|third|fourth|period|earlier|ago|before|three|six|nine|months?|ended|(?:19|20)[0-9][0-9]|q[1-4]|h[12]|fy\s?[0-9]*|[0-9]{1,2}|(?:jan|feb|mar|apr|may|jun|jul|aug|sep|oct|nov|dec)[a-z]*)){0,9},?\s(?:to|from|auf|à|al?|naar|till?|do)|(?:,?\s(?:[^.;!?()]|[.][^\s.;!?()]){0,90}?)?[\s,(]{1,3}(?:compared\s(?:with|to)|(?:in\scomparison|relative)\s(?:with|to)|versus|vs\.?|v\.|against|(?:up|down|higher|lower|improv\w+|widen\w+|narrow\w+|increas\w+|decreas\w+|reduc\w+)\sfrom|(?:wider|narrower|larger|smaller|bigger|higher|lower|more|less|better|worse)\sthan|unchanged\s(?:from|on|at)|gegenüber|nach|contre|frente\sa|rispetto\sa|contro|tegen|jämfört\smed|mot|mod|sammenlignet\smed|wobec|w\sporównaniu\sz)|\s?[(,]\s?(?:(?:fy|q[1-4]|h[12])?\s?(?:19|20)[0-9][0-9](?:[/-][0-9]{2,4})?\s?:|(?:prior|previous|last)[\s-](?:year|quarter|period)\s?:?|vorjahr\s?:?|n-1\s?:))", about_so_much!(), r"\s{0,3}\(?"));

/// "Net loss of €5 million, up 20% from €9 million": the share is none, and the loss goes on after it.
pub static FIND_LOSS_CHANGE: Pattern =
    Pattern::whole(r"(?i)\)?,?\s\(?(?:which\s(?:is|was)\s)?(?:(?:a|an)\s)?(?:up|down|(?:increase|decrease|improvement|reduction|decline|rise|widening|narrowing|change)(?:\sof)?|(?:widen|narrow|increas|decreas|improv|declin|reduc)(?:ed|ing))(?:\sby)?\s{0,3}");

/// The same loss once more: "€5 million, or $6 million", "€5 million ($6 million)".
pub static FIND_LOSS_AGAIN: Pattern = Pattern::whole(r"(?i),?\s\(?(?:or|i\.e\.)\s|\s\(");

/// "Losses of €5 million and €9 million in 2024 and 2023, respectively".
pub static FIND_LOSS_AND: Pattern = Pattern::whole(r"(?i),?\sand\s{1,3}");

pub static FIND_LOSS_YEARS: Pattern =
    Pattern::here(r"(?i)[^.;]{0,90}\brespectively\b|\s(?:in|for|during)\s(?:the\s(?:years?|quarters?|three|six|nine|first|second|third|fourth|prior|previous|same)\b|fiscal\b|fy|q[1-4]\b|(?:[a-z]+\s)?(?:19|20)[0-9][0-9]\b)");

/// "€9 million profit" and "lost a €9 million contract", after which it is no loss, whatever stands before it.
pub static FIND_PROFIT_AFTER: Pattern =
    Pattern::here(r"(?i)\)?\s{1,3}\(?(?:(?:net|operating|pre-?tax|gross|annual|quarterly)\s){0,2}(?:profits?|gains?|income|surplus|contracts?|orders?|deals?|customers?|clients?|projects?)\b");

/// "€5 million (loss)", "a €5 million net loss", "€5 million in losses", "a €5 million negative impact".
pub static FIND_LOSS_AFTER: Pattern =
    Pattern::here(r"(?i)\)?\s{1,3}(?:\(|(?:in|of)\s)?(negative\s[\w'’-]+|(?:(?:net|operating|pre-?tax|after-tax|annual|quarterly|full-year|trading|gross|total)\s){0,2}(?:loss(?:es)?|deficits?|shortfalls?))\b(?![\s-](?:ratio|rate|reserv|provision|allowance|absor|adjust|leader|cover|cap\b|limit|carry|event|severity|making|given))");

pub static FIND_RATE_AFTER: Pattern =
    Pattern::here(r"(?i)\s{0,2}/\s?[^\W\d_]{2,}|\s{1,3}(?:per|a|an|each)\s+(?!cent\b)(?:\w+\s){0,2}?(?:share|unit|year|month|week|day|hour|annum|head|person|user|customer|employee|tonne|ton|kg|km|mile|barrel|litre|liter|piece|item|sq|square)\b");

pub static FIND_BASIS_AFTER: Pattern =
    Pattern::here(r"(?i)(?:\.(?=\s(?-i:[a-z])))?\s{0,3},?\s{0,3}\(?(gross|net|brutto|netto)(?:\s?$|\)|[.,;:!?](?!\w)|\s{1,3}(?:[-–—(]|(?:of|and|or|in|for|per|to|from|on|at|by|with|while|but|vs|versus|before|after|is|was|are|were|und|oder|bzw|pro|im|für|von|aus)\b))");

pub static FIND_BASIS_BEFORE: Pattern =
    Pattern::search(r"(?i)(?<![\w-])(?<!\bto )(?<!\bwill )(?<!\bwould )(?<!\bcould )(?<!\bmay )(?<!\bmight )(gross|net|brutto|netto)\s?[:=]?\s{0,3}$");

pub static FIND_LISTED: Pattern =
    Pattern::whole(r"\s?,\s{1,3}|\s?,?\s{1,3}(?:and|or|&)\s{1,3}");

pub static FIND_LAST: Pattern =
    Pattern::whole(r"\s?,?\s{1,3}(?:and|or|&)\s{1,3}");

pub static FIND_ONE_AFTER: Pattern =
    Pattern::here(r"(?i)\s{0,2}/\s?[^\W\d_]{2,}|\s{1,3}(?:per|a|an|each)\s+(?!(?:cent|annum|year|quarter)\b)[^\W\d_]|,?\s{1,3}(?:par|stated|face)\s+value|\s{1,3}each\b");

pub static FIND_ONE_BEFORE: Pattern =
    Pattern::search(r"(?i)\b(?:per\s+(?:\w+\s+)?(?:share|unit|ADS|warrant|option)|(?:par|stated)\s+value|(?:stock|share|unit|exercise|strike|closing|conversion|market|redemption|offering)\s+prices?|liquidation\s+(?:preference|value))\b[^.;]{0,60}$|\b(?:each|every|per)\s+$");

pub static FIND_STATED: Pattern =
    Pattern::search(r"(?i)\bin\s(?:[^\W\d_]+\s|[A-Z]{0,3}[$€£¥₹]\s?)?(?:thousands|millions|billions|trillions|crores?|lakhs?)\b(?!\sof\s(?!US|dollars|euros?|pounds|yen|rupees))");

pub static FIND_HYPHENED: Pattern =
    Pattern::here(r"(?i)[-‐‑](?:thousand|million|billion|trillion|crore|lakh|millionen|milliarden|mio|mrd|mn|bn|per[- ]?cent|prozent)\b(?:[-‐‑ ](?:(?:US[- ]?)?dollars?|euros?|pounds?|sterling|yen|rupees?)\b)?");

pub static FIND_JOIN: Pattern =
    Pattern::here(concat!(r"(", gap!(), r")(-|–|—|to|and)(", gap!(), r")(?=[-−]?\S)"));

pub static FIND_BETWEEN: Pattern =
    Pattern::search(r"(?i)\b(between|from)\s{1,3}$");

pub static FIND_YEAR: Pattern =
    Pattern::whole(r"(?:19|20)[0-9]{2}");

pub static FIND_DATE: Pattern =
    Pattern::whole(r"(?:[0-9]{1,2}\.){1,2}(?:19|20)?[0-9]{2}");

pub static FIND_RUN_ON: Pattern =
    Pattern::here(r"(?:(?i:thousand|million|billion|trillion|crore|lakh|milliarden?)|Mio|Mrd)[A-Z]");

pub static FIND_IN_WORDS: Pattern =
    Pattern::search(concat!(r"(?i)\b(?:an?\s+)?", number_words!(), r"(?:(?:\s+|-)(?:and\s+)?(?:an?\s+)?", number_words!(), r"){0,8}(?:\s+an?)?\s+(?:thousand|lakhs?|million|crores?|billion|trillion|per\s?cent|percent)\b(?:\s+(?:US\s+)?(?:dollars|euros?|rupees|pounds|yen))?|\ban?\s+(?:hundred\s+)?(?:thousand|lakh|million|crore|billion|trillion)\b(?:\s+(?:US\s+)?(?:dollars|euros?|rupees|pounds|yen))?"));

#[cfg(test)]
mod tests {
    #[test]
    fn the_codes_are_those_of_the_table() {
        let codes = codes!().trim_start_matches("(?:").trim_end_matches(')');
        assert!(codes.split('|').eq(crate::vocab::common_codes()));
    }
}
