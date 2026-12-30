"""Write corpus.jsonl, filings.jsonl and review.jsonl from the cases below.

    python benchmarks/build_corpus.py

Every answer is typed in by hand; nothing here imports the library. A line is

    text | answer | currency

where the answer is a number (`5.2e7`), a percentage (`12.5%`), a range (`5e4..6e4`), any of
them after `~` for approximate, or `x` when the right answer is to give none. The currency is
an ISO code, `-` when none is written, or `?` when the mark is shared by several countries.
Header cases put the header, and a row label if there is one, first: `header >> label >> text`.
"""

from __future__ import annotations

import json
from decimal import Decimal
from pathlib import Path

CASES: dict[str, str] = {}

CASES["indian-scale"] = """
₹5.2 Cr | 5.2e7 | INR
₹5.2Cr | 5.2e7 | INR
₹ 5.2 cr | 5.2e7 | INR
₹5.2 CR | 5.2e7 | INR
₹5.2 Cr. | 5.2e7 | INR
₹5.2 crore | 5.2e7 | INR
₹5.2 crores | 5.2e7 | INR
₹5.2 Crores | 5.2e7 | INR
5.2 CRORE | 5.2e7 | -
5.0 Cr | 5e7 | -
5 Cr | 5e7 | -
5cr | 5e7 | -
80 lakh | 8e6 | -
80 lakhs | 8e6 | -
80 Lakh | 8e6 | -
80 LAKHS | 8e6 | -
80 lac | 8e6 | -
80 lacs | 8e6 | -
80 Lacs | 8e6 | -
80lakh | 8e6 | -
₹80L | 8e6 | INR
₹80 L | 8e6 | INR
₹80l | 8e6 | INR
₹5L | 5e5 | INR
INR 45 lacs | 4.5e6 | INR
INR 45 L | 4.5e6 | INR
45 lakh INR | 4.5e6 | INR
₹0.07 Cr | 7e5 | INR
₹0.5 lakh | 5e4 | INR
₹.5 lakh | 5e4 | INR
₹1.5 lakh crore | 1.5e12 | INR
₹1.5 lakh cr | 1.5e12 | INR
₹1.5 Lakh Crores | 1.5e12 | INR
₹1.5 lac crore | 1.5e12 | INR
₹1.5 L Cr | 1.5e12 | INR
11.11 lakh crore | 1.111e13 | -
₹3 thousand crore | 3e10 | INR
₹3.25 thousand crores | 3.25e10 | INR
1 crore | 1e7 | -
1 lakh | 1e5 | -
₹482.50 Cr | 4.825e9 | INR
₹5,200 Cr | 5.2e10 | INR
₹9,74,864 Cr | 9.74864e12 | INR
₹9,74,864 crore | 9.74864e12 | INR
₹48,213.60 crore | 4.8213600000e11 | INR
₹12,345.6 Cr | 1.23456e11 | INR
₹1.23456789 crore | 12345678.9 | INR
₹1.234567891 crore | 12345678.91 | INR
₹100 crore | 1e9 | INR
₹0.001 crore | 1e4 | INR
12.75 lakh | 1275000 | -
₹12.753 lakh | 1275300 | INR
₹2.47 lakh | 247000 | INR
₹2.47 crore | 24700000 | INR
"""

CASES["compound"] = """
1 crore 25 lakh | 12500000 | -
₹1 crore 25 lakh | 12500000 | INR
₹1 Cr 25 lakh | 12500000 | INR
₹1 Cr 25 L | 12500000 | INR
1 crore and 25 lakh | 12500000 | -
1 crore, 25 lakh | 12500000 | -
2 crore 30 lakh 50 thousand | 23050000 | -
₹3 lakh 40 thousand | 340000 | INR
5 lakh 5 thousand | 505000 | -
12 crore 5 lakh | 120500000 | -
1 lakh crore 500 crore | 1005000000000 | -
2 billion 300 million | 2300000000 | -
$1 million 200 thousand | 1200000 | ?
1 crore 25.5 lakh | 12550000 | -
₹10 crore 99 lakh | 109900000 | INR
2 crore 50 | x
1 crore 250 lakh | x
25 lakh 1 crore | x
5 lakh 5 lakh | x
1 crore 25 | x
"""

CASES["indian-grouping"] = """
1,00,000 | 1e5 | -
₹1,00,000 | 1e5 | INR
₹ 1,00,000 | 1e5 | INR
₹1,00,000.00 | 1e5 | INR
₹1,00,000.50 | 100000.50 | INR
12,34,567 | 1234567 | -
1,23,45,678 | 12345678 | -
12,34,56,789 | 123456789 | -
₹1,23,45,67,890 | 1234567890 | INR
₹7,85,250 | 785250 | INR
₹7,85,250/- | 785250 | INR
₹500/- | 500 | INR
₹ 25,000/- | 25000 | INR
₹14,98,00,000 | 149800000 | INR
₹2,50,00,000 | 25000000 | INR
₹9,22,436.38 | 922436.38 | INR
10,00,000 | 1e6 | -
INR 1,00,000 | 1e5 | INR
1,00,000 INR | 1e5 | INR
INR1,00,000 | 1e5 | INR
₹99,999 | 99999 | INR
₹1,000 | 1000 | INR
₹999 | 999 | INR
₹0 | 0 | INR
₹1,00,00,00,000 | 1e9 | INR
"""

CASES["international-scale"] = """
50k | 5e4 | -
50K | 5e4 | -
50 k | 5e4 | -
$50k | 5e4 | ?
€50K | 5e4 | EUR
50 thousand | 5e4 | -
2.5M | 2.5e6 | -
250M | 2.5e8 | -
$2.5M | 2.5e6 | ?
$2.5m | 2.5e6 | ?
$2.5 m | 2.5e6 | ?
£2.5m | 2.5e6 | GBP
€2.5m | 2.5e6 | EUR
2.5 Mn | 2.5e6 | -
2.5 mn | 2.5e6 | -
2.5mn | 2.5e6 | -
2.5 MN | 2.5e6 | -
2.5 MM | 2.5e6 | -
2.5MM | 2.5e6 | -
$2.5MM | 2.5e6 | ?
$2.5mm | 2.5e6 | ?
2.5 million | 2.5e6 | -
2.5 Million | 2.5e6 | -
2 millions | 2e6 | -
$52 million | 5.2e7 | ?
US$52 million | 5.2e7 | USD
USD 3.75 mn | 3.75e6 | USD
USD 3.75mn | 3.75e6 | USD
USD3.75mn | 3.75e6 | USD
3.75 mn USD | 3.75e6 | USD
2.5B | 2.5e9 | -
$2.5B | 2.5e9 | ?
$2.5b | 2.5e9 | ?
€2.5bn | 2.5e9 | EUR
2.5 Bn | 2.5e9 | -
2.5 BN | 2.5e9 | -
£2.5 billion | 2.5e9 | GBP
2.5 billions | 2.5e9 | -
$1.2 trillion | 1.2e12 | ?
US$1.2tn | 1.2e12 | USD
$1.2T | 1.2e12 | ?
US$ 1.2T | 1.2e12 | USD
₹52 million | 5.2e7 | INR
₹52 mn | 5.2e7 | INR
₹845 billion | 8.45e11 | INR
₹12.8 trillion | 1.28e13 | INR
INR 3.1 million | 3.1e6 | INR
1.234 million | 1234000 | -
$1.234 million | 1234000 | ?
$1.234bn | 1234000000 | ?
$ 1,250.5 million | 1250500000 | ?
$ 18,402 thousand | 18402000 | ?
€750 thousand | 750000 | EUR
£0.4m | 400000 | GBP
0.65M | 650000 | -
"""

CASES["international-grouping"] = """
100,000 | 1e5 | -
1,000,000 | 1e6 | -
1,234 | 1234 | -
12,345 | 12345 | -
123,456 | 123456 | -
123,456,789 | 123456789 | -
1,234.56 | 1234.56 | -
1,234.5 | 1234.5 | -
1,234.567 | 1234.567 | -
1234 | 1234 | -
1234.5 | 1234.5 | -
1234.56 | 1234.56 | -
1234.567 | 1234.567 | -
0.234 | 0.234 | -
0.5 | 0.5 | -
.75 | 0.75 | -
100 | 100 | -
100.00 | 100 | -
12.5 | 12.5 | -
12.50 | 12.50 | -
12.3456 | 12.3456 | -
€1.234,56 | 1234.56 | EUR
1.234,56 € | 1234.56 | EUR
€1.234.567 | 1234567 | EUR
1.234.567 | 1234567 | -
€12.345.678,90 | 12345678.90 | EUR
$1,000,000.00 | 1e6 | ?
US$1,234.56 | 1234.56 | USD
£1,234.56 | 1234.56 | GBP
€1,234.56 | 1234.56 | EUR
$ 1,234 | 1234 | ?
$18,402 | 18402 | ?
"""

CASES["currency"] = """
₹100 | 100 | INR
100 ₹ | 100 | INR
INR 100 | 100 | INR
inr 100 | 100 | INR
100 INR | 100 | INR
₹100 INR | 100 | INR
Rs 100 | 100 | ?
Rs. 100 | 100 | ?
Rs.100 | 100 | ?
Rs100 | 100 | ?
RS 100 | 100 | ?
rs. 100 | 100 | ?
100 Rs | 100 | ?
100 rupees | 100 | ?
1 rupee | 1 | ?
Rs. 1,50,000/- | 150000 | ?
Rs 5.2 Cr | 5.2e7 | ?
Rs. 5.2 crore | 5.2e7 | ?
Rs 5L | 5e5 | ?
Rs. 5 L | 5e5 | ?
Rs. 12,34,56,789 | 123456789 | ?
Rs. 5,000 INR | 5000 | INR
₨ 500 | 500 | ?
$100 | 100 | ?
$ 100 | 100 | ?
100$ | 100 | ?
100 dollars | 100 | ?
US$100 | 100 | USD
US$ 100 | 100 | USD
USD 100 | 100 | USD
USD100 | 100 | USD
100 USD | 100 | USD
usd 100 | 100 | USD
USD $100 | 100 | USD
$100 USD | 100 | USD
S$100 | 100 | SGD
A$100 | 100 | AUD
C$100 | 100 | CAD
HK$100 | 100 | HKD
NZ$100 | 100 | NZD
SGD 100 | 100 | SGD
AUD 2.5m | 2.5e6 | AUD
$100 SGD | 100 | SGD
€100 | 100 | EUR
100€ | 100 | EUR
100 € | 100 | EUR
EUR 100 | 100 | EUR
100 euros | 100 | EUR
£100 | 100 | GBP
GBP 100 | 100 | GBP
AED 2.5 million | 2.5e6 | AED
PKR 5 lakh | 5e5 | PKR
Rs 5 lakh PKR | 5e5 | PKR
NPR 1,00,000 | 1e5 | NPR
LKR 500 | 500 | LKR
JPY 5,000 | 5000 | JPY
CHF 2.5m | 2.5e6 | CHF
₹100 USD | x
€100 USD | x
$100 INR | x
₹5 lakh $ | x
"""

CASES["negative"] = """
(1,200) | -1200 | -
( 1,200 ) | -1200 | -
(1,200.50) | -1200.50 | -
(₹1,200) | -1200 | INR
₹(1,200) | -1200 | INR
₹ (1,200) | -1200 | INR
(₹1,20,500) | -120500 | INR
($1,200) | -1200 | ?
$(1,200) | -1200 | ?
(US$1,200) | -1200 | USD
(1,200) INR | -1200 | INR
(₹5.2 Cr) | -5.2e7 | INR
₹(5.2) Cr | -5.2e7 | INR
(5.2 crore) | -5.2e7 | -
(5.2) crore | -5.2e7 | -
($2.5m) | -2.5e6 | ?
$(2.5)m | -2.5e6 | ?
(80 lakh) | -8e6 | -
-1,200 | -1200 | -
- 1,200 | -1200 | -
−1,200 | -1200 | -
–1,200 | -1200 | -
-₹1,200 | -1200 | INR
₹-1,200 | -1200 | INR
- ₹1,200 | -1200 | INR
-₹5.2 Cr | -5.2e7 | INR
-$2.5M | -2.5e6 | ?
-US$2.5M | -2.5e6 | USD
-0.5 | -0.5 | -
+1,200 | 1200 | -
+₹1,200 | 1200 | INR
(12.5%) | -12.5% | -
-12.5% | -12.5% | -
-25 bps | -0.25% | -
(9,874.30) | -9874.30 | -
-(1,200) | x
(1,200 | x
1,200) | x
(-1,200) | x
--1,200 | x
((1,200)) | x
"""

CASES["approximate"] = """
~5 Cr | ~5e7 | -
~ 5 Cr | ~5e7 | -
~₹5 Cr | ~5e7 | INR
₹~5 Cr | ~5e7 | INR
≈₹5 Cr | ~5e7 | INR
approx 5 Cr | ~5e7 | -
approx. 5 Cr | ~5e7 | -
approx. ₹5 Cr | ~5e7 | INR
Approx ₹5 Cr | ~5e7 | INR
approximately ₹5 crore | ~5e7 | INR
around ₹5 crore | ~5e7 | INR
Around 50k | ~5e4 | -
about $2.5 million | ~2.5e6 | ?
roughly 80 lakh | ~8e6 | -
nearly ₹1 lakh crore | ~1e12 | INR
circa £2m | ~2e6 | GBP
₹5 Cr approx | ~5e7 | INR
₹5 Cr approx. | ~5e7 | INR
₹5 Cr (approx) | ~5e7 | INR
₹5 Cr (approx.) | ~5e7 | INR
~12% | ~12% | -
about 50 bps | ~0.5% | -
~50-60k | ~5e4..6e4 | -
around ₹5-6 lakh | ~5e5..6e5 | INR
~1,00,000 | ~1e5 | -
over ₹5 Cr | x
more than ₹5 Cr | x
up to ₹5 Cr | x
under 50k | x
below ₹10 lakh | x
at least $5M | x
above ₹10 lakh | x
₹5 Cr+ | x
50k+ | x
>₹5 Cr | x
<5% | x
less than 5% | x
"""

CASES["range"] = """
50-60k | 5e4..6e4 | -
50–60k | 5e4..6e4 | -
50—60k | 5e4..6e4 | -
50 - 60k | 5e4..6e4 | -
50 to 60k | 5e4..6e4 | -
50k-60k | 5e4..6e4 | -
50k to 60k | 5e4..6e4 | -
₹50-60k | 5e4..6e4 | INR
₹50k-₹60k | 5e4..6e4 | INR
5-10 lakh | 5e5..1e6 | -
₹5-10 lakh | 5e5..1e6 | INR
₹5 - ₹10 lakh | 5e5..1e6 | INR
₹5 lakh - ₹10 lakh | 5e5..1e6 | INR
₹5 lakh to 10 lakh | 5e5..1e6 | INR
5 to 10 lakhs INR | 5e5..1e6 | INR
between ₹5 lakh and ₹10 lakh | 5e5..1e6 | INR
between 5 and 10 lakh | 5e5..1e6 | -
from ₹5 lakh to ₹10 lakh | 5e5..1e6 | INR
₹1.5-2 Cr | 1.5e7..2e7 | INR
1.5–2.5 crore | 1.5e7..2.5e7 | -
90 lakh - 1.2 Cr | 9e6..1.2e7 | -
₹90 lakh to ₹1.2 crore | 9e6..1.2e7 | INR
₹50,000 - 1 lakh | 5e4..1e5 | INR
₹50,000 to ₹1 lakh | 5e4..1e5 | INR
$10-15 million | 1e7..1.5e7 | ?
$10m-$15m | 1e7..1.5e7 | ?
US$10-15 mn | 1e7..1.5e7 | USD
€1.5-2bn | 1.5e9..2e9 | EUR
1,000-2,000 | 1000..2000 | -
₹1,000 - ₹2,000 | 1000..2000 | INR
₹1,00,000 - ₹2,00,000 | 1e5..2e5 | INR
10-12% | 10%..12% | -
10% - 12% | 10%..12% | -
10 to 12 percent | 10%..12% | -
25-50 bps | 0.25%..0.5% | -
500k-1M | 5e5..1e6 | -
900k to 1.2 million | 9e5..1.2e6 | -
$1,500-2,500 | 1500..2500 | ?
₹1,000-2,000 Cr | 1e10..2e10 | INR
90-1.2 Cr | x
60k-50k | x
60-50k | x
₹5 lakh - $10 lakh | x
5% - 10 lakh | x
2019-2020 | x
2024-25 | x
12-05-2024 | x
5-10-15 | x
5 lakh - 10 | x
₹10 lakh to ₹5 lakh | x
"""

CASES["percent"] = """
12.5% | 12.5% | -
12.5 % | 12.5% | -
12.50% | 12.50% | -
12.5 percent | 12.5% | -
12.5 per cent | 12.5% | -
12.5 pct | 12.5% | -
0% | 0% | -
100% | 100% | -
0.05% | 0.05% | -
1,250% | 1250% | -
1.234% | 1.234% | -
25 bps | 0.25% | -
25bps | 0.25% | -
25 BPS | 0.25% | -
1 bp | 0.01% | -
150 basis points | 1.5% | -
12.5 bps | 0.125% | -
1,250 bps | 12.5% | -
+25 bps | 0.25% | -
₹12% | x
12% crore | x
$5% | x
5 lakh % | x
12%% | x
"""

CASES["unclear"] = """
5L | x
5 L | x
5l | x
80L | x
5m | x
5 m | x
5T | x
5 t | x
5b | x
5mm | x
2.5 mm | x
1.234 | x
12.345 | x
123.456 | x
$1.234 | x
€1.234 | x
1.234 € | x
USD 1.234 | x
EUR 12.345 | x
12,50 | x
€12,50 | x
1,5 | x
0,75 | x
1,23,456.00 Cr | x
₹1,23,456.00 Cr | x
₹48,213.60 Cr | x
75,000.00 Cr | x
1,234.50 CR | x
₹1.234 | 1.234 | INR
£1.234 | 1.234 | GBP
"""

CASES["not-an-amount"] = """
 | x
abc | x
nil | x
N/A | x
- | x
₹ | x
crore | x
Cr | x
% | x
lakh crore | x
1,0000 | x
1,000,00 | x
12,34,56 | x
,100 | x
100, | x
1,,000 | x
1.2.3 | x
1.23.456 | x
1..5 | x
1,23.456 | x
10,0,000 | x
0,123 | x
500 Dr | x
1,23,456.00 Dr | x
₹500 debit | x
Cr 500 | x
5 kg | x
5 km | x
10 litres | x
5 lakh units | x
100 shares | x
5 10 | x
₹5 lakh ₹10 lakh | x
₹100 and $200 | x
1 234 567 | x
12 May 2024 | x
FY25 | x
Q1 | x
2024/25 | x
10:30 | x
1e5 | x
1.5e6 | x
५ लाख | x
₹५०० | x
١٢٣ | x
5² | x
½ crore | x
5 lakh p.a. | x
₹500/kg | x
₹5 lakh per month | x
#5 | x
5* | x
five crore | x
5 cores | x
5 crorepati | x
₹₹500 | x
infinity | x
NaN | x
"""

CASES["default-currency"] = """
USD :: $100 | 100 | USD
SGD :: $100 | 100 | SGD
AUD :: $2.5m | 2.5e6 | AUD
INR :: Rs 5 lakh | 5e5 | INR
PKR :: Rs 5 lakh | 5e5 | PKR
INR :: 5 lakh | 5e5 | INR
INR :: 1,00,000 | 1e5 | INR
INR :: ₹100 | 100 | INR
USD :: ₹100 | 100 | INR
INR :: $100 | 100 | ?
USD :: €100 | 100 | EUR
USD :: 12% | 12% | -
INR :: 5L | 5e5 | INR
USD :: 5m | 5e6 | USD
INR :: 1,23,456.00 Cr | x
USD :: $50-60k | 5e4..6e4 | USD
"""

CASES["header"] = """
(₹ in crore) >>>> 5.2 | 5.2e7 | INR
(₹ in crores) >>>> 5.2 | 5.2e7 | INR
₹ in crore >>>> 48,213.60 | 4.82136e11 | INR
Revenue (₹ in crore) >>>> 48,213.60 | 4.82136e11 | INR
Revenue (₹ crore) >>>> 48,213.60 | 4.82136e11 | INR
Revenue (₹ Cr) >>>> 48,213.60 | 4.82136e11 | INR
Revenue (₹ Cr.) >>>> 5.2 | 5.2e7 | INR
Revenue (Rs. Cr) >>>> 5.2 | 5.2e7 | ?
Revenue (INR Cr) >>>> 5.2 | 5.2e7 | INR
Revenue ₹ Cr >>>> 5.2 | 5.2e7 | INR
Revenue in ₹ crore >>>> 5.2 | 5.2e7 | INR
Revenue (in ₹ Cr) >>>> 5.2 | 5.2e7 | INR
(in crore) >>>> 5.2 | 5.2e7 | -
(In Crores) >>>> 5.2 | 5.2e7 | -
(₹ in lakhs) >>>> 1,234.56 | 123456000 | INR
(₹ in lakh) >>>> (1,340.20) | -134020000 | INR
(₹ in Lacs) >>>> 45 | 4.5e6 | INR
(Rs. in Lakhs) >>>> 45 | 4.5e6 | ?
(Rs in lacs) >>>> 45 | 4.5e6 | ?
(Rupees in lakhs) >>>> 45 | 4.5e6 | ?
(Indian Rupees in lakhs) >>>> 45 | 4.5e6 | INR
(INR lakhs) >>>> 45 | 4.5e6 | INR
(INR in lakhs) >>>> 45 | 4.5e6 | INR
(₹ L) >>>> 45 | 4.5e6 | INR
(₹ in L) >>>> 45 | 4.5e6 | INR
(Amount in ₹ lakhs) >>>> 45 | 4.5e6 | INR
All amounts in ₹ lakhs >>>> 45 | 4.5e6 | INR
All amounts are in ₹ lakhs unless otherwise stated >>>> 45 | 4.5e6 | INR
All figures in INR crore, unless stated otherwise >>>> 5.2 | 5.2e7 | INR
(₹ in lakh crore) >>>> 1.5 | 1.5e12 | INR
(₹ lakh crore) >>>> 1.5 | 1.5e12 | INR
(₹ in thousand crore) >>>> 3 | 3e10 | INR
Rs. '000 >>>> 612.45 | 612450 | ?
Rs '000 >>>> 612 | 612000 | ?
₹ '000 >>>> 612 | 612000 | INR
(₹ in '000) >>>> 612 | 612000 | INR
(₹ in 000s) >>>> 612 | 612000 | INR
(in '000s) >>>> 612 | 612000 | -
('000) >>>> 612 | 612000 | -
$'000 >>>> 612 | 612000 | ?
$000 >>>> 612 | 612000 | ?
$000s >>>> 612 | 612000 | ?
US$'000 >>>> 612 | 612000 | USD
£'000 >>>> 612 | 612000 | GBP
£000 >>>> 612 | 612000 | GBP
USD '000 >>>> 612 | 612000 | USD
A$'000 >>>> 612 | 612000 | AUD
€ ’000 >>>> 612 | 612000 | EUR
in thousands >>>> 18,402 | 18402000 | -
(in thousands) >>>> 18,402 | 18402000 | -
($ in thousands) >>>> 18,402 | 18402000 | ?
(In thousands of U.S. dollars) >>>> 18,402 | 18402000 | USD
(in thousands of US dollars) >>>> 18,402 | 18402000 | USD
(Dollars in thousands) >>>> 18,402 | 18402000 | ?
(Amounts in thousands) >>>> $ 18,402 | 18402000 | ?
(expressed in thousands of Canadian dollars) >>>> 18,402 | 18402000 | CAD
figures in millions >>>> 18,402 | 18402000000 | -
Figures in millions >>>> 2,871 | 2871000000 | -
(in millions) >>>> 2,871 | 2871000000 | -
(In millions) >>>> $ 2,871 | 2871000000 | ?
($ in millions) >>>> 2,871 | 2871000000 | ?
($ millions) >>>> 2,871 | 2871000000 | ?
($ million) >>>> 2,871 | 2871000000 | ?
($M) >>>> 2,871 | 2871000000 | ?
($m) >>>> 2,871 | 2871000000 | ?
($mm) >>>> 2,871 | 2871000000 | ?
($ mn) >>>> 2,871 | 2871000000 | ?
USD mn >>>> 2,871 | 2871000000 | USD
(USD mn) >>>> 2,871 | 2871000000 | USD
(USD millions) >>>> 2,871 | 2871000000 | USD
(USDm) >>>> 2,871 | 2871000000 | USD
(US$m) >>>> 2,871 | 2871000000 | USD
US$ million >>>> 2,871 | 2871000000 | USD
£m >>>> 12.5 | 12500000 | GBP
€m >>>> 12.5 | 12500000 | EUR
€ million >>>> 12.5 | 12500000 | EUR
€ in millions >>>> 12.5 | 12500000 | EUR
in EUR million >>>> 12.5 | 12500000 | EUR
€bn >>>> 12.5 | 12500000000 | EUR
£bn >>>> 12.5 | 12500000000 | GBP
($ in billions) >>>> 1.234 | 1234000000 | ?
($B) >>>> 1.2 | 1200000000 | ?
in USD billion >>>> 1.2 | 1200000000 | USD
(₹ in million) >>>> 6,318.90 | 6318900000 | INR
(₹ million) >>>> 6,318.90 | 6318900000 | INR
(₹ mn) >>>> 6,318.90 | 6318900000 | INR
(₹ in billion) >>>> 48.2 | 48200000000 | INR
(₹ bn) >>>> 48.2 | 48200000000 | INR
($ in hundreds of thousands) >>>> 17,115 | 1711500000 | ?
₹ in crore >>>> 1.234 | 12340000 | INR
(₹) >>>> 1,234 | 1234 | INR
Amount (₹) >>>> 1,234 | 1234 | INR
Price in USD >>>> 1,234 | 1234 | USD
Revenue >>>> 1,234 | x
Revenue >>>> 5.2 Cr | 5.2e7 | -
(₹ in crore) >>>> ₹5.2 | 5.2e7 | INR
(₹ in crore) >>>> Rs 5.2 | 5.2e7 | INR
($ in millions) >>>> USD 5.2 | 5200000 | USD
(₹ in crore) >>>> 5-6 | 5e7..6e7 | INR
(₹ in crore) >>>> ~5 | ~5e7 | INR
(₹ in crore) >>>> 0 | 0 | INR
(₹ in crore) >>>> -5.2 | -5.2e7 | INR
"""

CASES["header-traps"] = """
(₹ in crore) >>>> 12.5% | 12.5% | -
(₹ in crore) >>>> 25 bps | 0.25% | -
(in millions) >>>> 21.4% | 21.4% | -
(₹ in crore) >>>> 45 lakh | 4.5e6 | INR
(₹ in crore) >>>> ₹45 lakh | 4.5e6 | INR
(₹ in crore) >>>> 5.2 crore | 5.2e7 | INR
(₹ in crore) >>>> 5.2 Cr | 5.2e7 | INR
(₹ in lakhs) >>>> 5.2 crore | 5.2e7 | INR
($ in millions) >>>> 2.5 billion | 2.5e9 | ?
($ in millions) >>>> $750k | 7.5e5 | ?
(₹ in crore) >>>> 5L | 5e5 | INR
(₹ in crore) >>>> $5.2 | x
(₹ in crore) >>>> US$ 5.2 million | x
(USD mn) >>>> ₹5.2 | x
(USD mn) >>>> €5.2 | x
($ in millions) >>>> ₹5.2 | x
(₹ in crore) >>>> nil | x
(₹ in crore) >>>> - | x
(₹ in crore) >>>> 1,0000 | x
(₹ in crore, except per share data) >> Revenue from operations >> 48,213.60 | 4.82136e11 | INR
(₹ in crore, except per share data) >> Earnings per share, basic >> 42.18 | 42.18 | INR
(₹ in crore, except per share data) >> Basic EPS (₹) >> 42.18 | 42.18 | INR
(₹ in crore, except EPS) >> EPS >> 42.18 | 42.18 | INR
(₹ in crore, except per share data) >> Dividend per share >> 5.50 | 5.50 | INR
(₹ in crore, except per share data) >> Dividend per equity share >> 5.50 | 5.50 | INR
(₹ in crore, except per share data) >> Profit after tax >> 6,318.90 | 6.3189e10 | INR
(₹ in crore, except per share data) >> Equity share capital >> 1,498.00 | 1.498e10 | INR
(in millions, except per share amounts) >> Net sales >> 18,402 | 18402000000 | -
(in millions, except per share amounts) >> Diluted EPS >> $ 4.27 | 4.27 | ?
(in millions, except per share amounts) >> Net income per share - diluted >> 4.27 | 4.27 | -
($ in millions, except per share data) >> Diluted earnings per share >> 4.27 | 4.27 | ?
($ in millions, except per-share data) >> Diluted earnings per share >> 4.27 | 4.27 | ?
(In thousands, except share and per share data) >> Weighted average shares outstanding >> 149,800,000 | 149800000 | -
(In thousands, except share and per share data) >> Net sales >> 18,402 | 18402000 | -
(In thousands, except share and per share data) >> Basic earnings per share >> 1.05 | 1.05 | -
(₹ in crore, except percentages) >> Tax rate >> 21.4% | 21.4% | -
($ in millions, excluding per share data) >> Diluted EPS >> 4.27 | 4.27 | ?
(₹ in crore) >> Revenue >> 5.2 | 5.2e7 | INR
(₹ in crore) >> Earnings per share >> 42.18 | x
Revenue grew ₹5 crore >>>> 1,234 | x
Deals above ₹10 lakh >>>> 1,234 | x
Form 10-K (in millions) >>>> 2,871 | 2871000000 | -
Series B funding (USD mn) >>>> 12 | 12000000 | USD
Total expenses (B) >>>> 1,234 | x
₹ in crore; USD in million >>>> 5.2 | x
Balance (Cr) >>>> 1,234 | x
Growth (%) >>>> 12.5% | 12.5% | -
"""


#: Headers, row labels and cells as printed in reports published in 2024-2026 by Reliance, Tata
#: Steel, Tata Industries, L&T, Indian Oil, BirlaNu, Sayaji Hotels, Balaji Phosphates, Amal, NSE
#: and BSE filers, HM Treasury, UKGI, Marks & Spencer, Deutsche Bahn, Liebherr, Citibank Pakistan,
#: and companies listed in Australia, Singapore and Hong Kong. The parser existed when these were
#: collected, and was corrected where it got them wrong. The odd letter before "crore" is what a
#: rupee sign turns into when a PDF is converted to text.
FILINGS: dict[str, str] = {}

FILINGS["filing-header"] = """
Amount in (Lakhs) >>>> 5.2 | 5.2e5 | -
(I in crore) >>>> 5.2 | 5.2e7 | -
(H in crore) >>>> 5.2 | 5.2e7 | -
(K in crore) >>>> 5.2 | 5.2e7 | -
(J in crore) >>>> 57,472.08 | 5.747208e11 | -
(I crore) >>>> 5.2 | 5.2e7 | -
X Crores >>>> 597.58 | 5.9758e9 | -
(X Crores, except ratios) >>>> (597.58) | -5.9758e9 | -
( in crore) >>>> 5.2 | 5.2e7 | -
(` lakh) >>>> 5.2 | 5.2e5 | -
(` In lakhs) >>>> 5.2 | 5.2e5 | -
Lakhs) >>>> 5.2 | 5.2e5 | -
(₹ in Lakhs, otherwise stated) >>>> 5.2 | 5.2e5 | INR
(All amount in ₹. Lakhs unless otherwise stated) >>>> 5.2 | 5.2e5 | INR
(All amount in . Lakhs unless otherwise stated) >>>> 5.2 | 5.2e5 | -
(Currency: Indian rupees in lakhs) >>>> 5.2 | 5.2e5 | INR
(In INR Lakhs) >>>> 5.2 | 5.2e5 | INR
INR in lakhs >>>> 5.2 | 5.2e5 | INR
(Amount in Rs. Lakhs) >>>> 5.2 | 5.2e5 | ?
Rs. (In Lakhs) >>>> 5.2 | 5.2e5 | ?
(Rs.in Lakhs) >>>> 5.2 | 5.2e5 | ?
(in Rs. In Lakhs) >>>> 5.2 | 5.2e5 | ?
Amount Unspent (Rs. In Lakhs) >>>> 5.2 | 5.2e5 | ?
(in USD $ in Lakhs) >>>> 5.2 | 5.2e5 | USD
(US $ million) >>>> 5.2 | 5.2e6 | USD
(Rupees in `000) >>>> 5,200 | 5.2e6 | ?
------------------ (Rupees in '000) ------------------ >>>> 5,200 | 5.2e6 | ?
---------------------- Rupees in 000-------------------------- >>>> 5,200 | 5.2e6 | ?
$‘000 Franking >>>> 5,200 | 5.2e6 | ?
$’000 $’000 >>>> 5,200 | 5.2e6 | ?
Transaction costs ($ Millions) >>>> 5.2 | 5.2e6 | ?
S$'000 S$'000 S$'000 >>>> 5,200 | 5.2e6 | SGD
S$' million >>>> 5.2 | 5.2e6 | SGD
HK$’000 >>>> 5,200 | 5.2e6 | HKD
Profit attributable to the owners of the Company (S$'000) >>>> 5,200 | 5.2e6 | SGD
In £m >>>> 5.2 | 5.2e6 | GBP
In £bn >>>> 5.2 | 5.2e9 | GBP
£ ‘000 >>>> 5,200 | 5.2e6 | GBP
(in £000’s) >>>> 5,200 | 5.2e6 | GBP
Summary table, 2025-26, all figures presented in £000’s >>>> 5,200 | 5.2e6 | GBP
Net insurance contract assets/(liabilities) (£m) >>>> (5.2) | -5.2e6 | GBP
£’000 per FTE >>>> 52 | 5.2e4 | GBP
Contractual assets / € million >>>> 52 | 5.2e7 | EUR
Equity and liabilities in € m >>>> 52 | 5.2e7 | EUR
('000 TONNES) >>>> 52 | 5.2e4 | -
Foreign currencies in Million >>>> 52 | 5.2e7 | -
(in Rs.) >>>> 5.20 | 5.2 | ?
(Figure in Rupees) >>>> 5,200 | 5200 | ?
Nominal value of equity shares (in INR) >>>> 10 | 10 | INR
Diluted (in Rs.) >>>> 5.20 | 5.2 | ?
(f) Basic earnings per share (in INR) [(a)/(b)] >>>> 5.20 | 5.2 | INR
(g) Diluted earnings per share (in INR) [(a)/(d)] >>>> 5.20 | 5.2 | INR
Details of CSR amount spent against other than ongoing projects: Rs. in Lacs >>>> 5.2 | 5.2e5 | ?
(Rs./Lakhs) >>>> 5.2 | x
Contractual assets/ million >>>> 5.2 | x
₹ crore US$ billion* >>>> 5.2 | x
(USD in Lakhs) (Rs. In Lakhs) >>>> 5.2 | x
(Indian Rupees Ten Lakhs only) >>>> 5.2 | x
(four crores seventy lakh) >>>> 5.2 | x
(fifty-seven crores) >>>> 5.2 | x
rounded off to the nearest thousand dollars >>>> 5,200 | x
The financial information presented is rounded to the nearest £m. >>>> 5.2 | x
"""

FILINGS["filing-row"] = """
Amount in (Lakhs) >> Revenue from operations >> 1,234.5 | 1.2345e8 | -
Amount in (Lakhs) >> Paid-up equity share capital >> 1,234.5 | 1.2345e8 | -
Amount in (Lakhs) >> Share of profit (loss) of associates and joint ventures accounted for using equity method >> 12 | 1.2e6 | -
Amount in (Lakhs) >> Payments to acquire or redeem entity's shares >> 12 | 1.2e6 | -
Amount in (Lakhs) >> Net cash flows from (used in) operations >> (12) | -1.2e6 | -
Amount in (Lakhs) >> Face value of equity share capital >> 10 | x
Amount in (Lakhs) >> Debt equity ratio >> 0.45 | x
Amount in (Lakhs) >> Interest service coverage ratio >> 4.5 | x
Amount in (Lakhs) >> Basic earnings (loss) per share from continuing operations >> 4.5 | x
Amount in (Lakhs) >> Diluted earnings (loss) per share from continuing and discontinued operations >> 4.5 | x
(X Crores, except ratios) >> Debt equity ratio >> 0.45 | 0.45 | -
(X Crores, except ratios) >> Total income >> 45 | 4.5e8 | -
(All amounts in Indian Rupees in Lakhs, except for share data or as otherwise stated) >> Diluted earnings per share >> 4.5 | 4.5 | INR
(All amounts in Indian Rupees in Lakhs, except for share data or as otherwise stated) >> Total income >> 4.5 | 4.5e5 | INR
(All amounts in Indian Rupees in Lakhs, except for share data or as otherwise stated) >> Shares outstanding at the end of the year >> 75,00,000 | 7500000 | -
(All amounts in Indian Rupees in Lakhs, except for share data or as otherwise stated) >> Bonus Shares issued >> 45 | x
(All amounts in Indian Rupees in Lakhs, except for share data or as otherwise stated) >> Face value of equity share capital >> 10 | x
(All amounts in Indian Rupees in Lakhs, except for share data or as otherwise stated) >> Shares issued on exercise of employee share options >> 45 | x
"""


#: Found by a review of the code after 0.1.0. Most were read wrongly without saying so; the parser
#: was corrected to these answers.
REVIEW: dict[str, str] = {}

REVIEW["review-header"] = """
Revenue excluding GST (₹ in crore) >>>> 100 | 1e9 | INR
Revenue excluding GST in ₹ crore >>>> 100 | 1e9 | INR
Sales excluding VAT - £m >>>> 100 | 1e8 | GBP
Revenue net of tax (€ million) >>>> 100 | 1e8 | EUR
₹ in crore (excluding GST) >> Revenue >> 100 | 1e9 | INR
₹ in crore (excluding GST) >> GST payable >> 100 | x
₹ in crore, excluding discontinued operations >> Loss from discontinued operations >> 5 | x
₹ in crore, excluding discontinued operations >> Revenue >> 5 | 5e7 | INR
₹ Millon >>>> 100 | x
€ in milions >>>> 100 | x
₹ (Lkhs) >>>> 100 | x
$ mil >>>> 100 | x
R$ mil >>>> 100 | 1e5 | BRL
£'m >>>> 100 | 1e8 | GBP
₹ in 00,000 >>>> 100 | 1e7 | INR
£'000,000 >>>> 100 | 1e8 | GBP
(₹ 00,00,000) >>>> 100 | 1e9 | INR
Rs.(000) >>>> 100 | 1e5 | ?
Revenue (000) >>>> 100 | 1e5 | -
$ x 1,000 >>>> 100 | 1e5 | ?
US$ in 1000s >>>> 100 | 1e5 | USD
R$ million >>>> 100 | 1e8 | BRL
B$ million >>>> 100 | x
NT$ in thousands >>>> 100 | 1e5 | TWD
(RMB million) >>>> 100 | 1e8 | CNY
(Millions of yen) >>>> 100 | 1e8 | JPY
(in billions of won) >>>> 100 | 1e11 | KRW
RM'000 >>>> 100 | 1e5 | MYR
in Mrd. € >>>> 100 | 1e11 | EUR
in Tsd. € >>>> 100 | 1e5 | EUR
TEUR >>>> 100 | 1e5 | EUR
in Mio. € >>>> 1.234 | x
in Mio. € >>>> 1,234 | x
in Mio. € >>>> 1.234,5 | 1234500000 | EUR
in Mio. € >>>> 12,5 | 12500000 | EUR
(Unit: 100 million yen) >>>> 100 | 1e10 | JPY
in 100 million yen >>>> 100 | 1e10 | JPY
Amounts in RMB 10 thousand >>>> 100 | 1e6 | CNY
Unit: 10,000 yuan >>>> 100 | 1e6 | CNY
Expressed in US$1,000 >>>> 100 | 1e5 | USD
₹ in 100 crore >>>> 100 | 1e11 | INR
(100 million yen) >>>> 100 | x
RMB 10,000 >>>> 100 | x
(US$1,000) >>>> 100 | x
¥ (百万円) >>>> 100 | x
(em milhares de reais) >>>> 100 | 1e5 | BRL
(en miles de €) >>>> 100 | 1e5 | EUR
tys. zł >>>> 100 | 1e5 | PLN
₹ Arab >>>> 100 | x
¥ oku >>>> 100 | x
in Tausend € >>>> 100 | 1e5 | EUR
($ omitted 000) >>>> 100 | 1e5 | ?
Sales excluding VAT, $, Cr >>>> 100 | x
Asia ($) >>>> 100 | 100 | ?
Revenue 2025 (USD) >>>> 100 | 100 | USD
Loans above ₹10 lakh ($ in millions) >>>> 100 | x
₹ Zillions >>>> 100 | x
Revenue (₹) Lkhs >>>> 100 | x
Lkhs of ₹ >>>> 100 | x
₹ 1000s >>>> 100 | 1e5 | INR
€ 10,000s >>>> 100 | 1e6 | EUR
Revenue ($) mil >>>> 100 | x
Milions, USD >>>> 100 | x
Revenue (€) m >>>> 100 | x
$ 10^6 >>>> 100 | x
$ 1k >>>> 100 | x
1000s of customers ($) >>>> 100 | x
Great Lakes ($) >>>> 100 | 100 | ?
Bill ($) >>>> 100 | 100 | ?
Note (a) Note (b) S$'000 >>>> 100 | 1e5 | SGD
INR value >>>> 100 | 100 | INR
Billings ($) >>>> 100 | 100 | ?
Core revenue ($) >>>> 100 | 100 | ?
"""

REVIEW["review-row"] = """
($ in millions) >> Employees >> 42 | x
($ in millions) >> Headcount >> 42 | x
($ in millions) >> Total customers >> 42 | x
($ in millions) >> Revenue growth >> 42 | x
($ in millions) >> Operating margin >> 42 | x
($ in millions) >> Debtor days >> 42 | x
($ in millions) >> Inventory turnover >> 42 | x
($ in millions) >> Effective tax rate >> 42 | x
($ in millions) >> Return on equity >> 42 | x
($ in millions) >> Average revenue per user >> 42 | x
($ in millions) >> Dividend yield >> 42 | x
($ in millions) >> Return on plan assets >> 42 | 4.2e7 | ?
($ in millions) >> Employee benefits expense >> 42 | 4.2e7 | ?
($ in millions) >> Advances from customers >> 42 | 4.2e7 | ?
($ in millions) >> Turnover >> 42 | 4.2e7 | ?
($ in millions) >> Borrowings due within 90 days >> 42 | 4.2e7 | ?
($ in millions) >> Effect of exchange rate changes on cash >> 42 | 4.2e7 | ?
($ in millions) >> Growth capital expenditure >> 42 | 4.2e7 | ?
($ in millions) >> Revenue growth >> 12% | 12% | -
(₹ in crore) >> Debt/Equity >> 2.5 | x
(₹ in crore) >> Net debt to EBITDA >> 2.5 | x
(₹ in crore) >> Dividend payout >> 2.5 | x
($ in millions) >> Capex to sales >> 2.5 | x
($ in millions) >> Interest cover >> 2.5 | x
($ in millions) >> Cost of equity >> 2.5 | x
($ in millions) >> Share price >> 2.5 | x
($ in millions) >> Gross margin >> 2.5 | 2.5e6 | ?
($ in millions) >> Deferred revenue/income >> 2.5 | 2.5e6 | ?
($ in millions) >> Conversion of debt to equity >> 2.5 | 2.5e6 | ?
($ in millions) >> Transfer to capital reserve >> 2.5 | 2.5e6 | ?
($ in millions) >> Margin money deposits >> 2.5 | 2.5e6 | ?
"""

REVIEW["review-format"] = """
1 234,56 € | 1234.56 | EUR
€12 500 | 12500 | EUR
R12 500 | 12500 | ZAR
SEK 1 234 567 | 1234567 | SEK
12 500 | x
5 123 € | x
CHF 1'234'567.50 | 1234567.5 | CHF
1'000 | 1000 | -
R$ 1.234,56 | 1234.56 | BRL
₩1,000,000 | 1e6 | KRW
₦5 million | 5e6 | NGN
₱500 | 500 | PHP
kr 1.234,50 | 1234.5 | ?
zł 1 234,56 | 1234.56 | PLN
RM 5 million | 5e6 | MYR
3,4 Mrd. € | 3.4e9 | EUR
€1,2 Mio | 1.2e6 | EUR
1.234 Mio. € | x
500 T€ | 5e5 | EUR
500 TEUR | 5e5 | EUR
12,5 TCHF | 12500 | CHF
€1.2T | 1.2e12 | EUR
R2 | x
B$5 | x
"""


#: Headers, rows and amounts in other European languages. The phrases are those of annual reports.
LANGUAGES: dict[str, str] = {}

LANGUAGES["language-header"] = """
(en milliers d'euros) >>>> 100 | 1e5 | EUR
(en milliers d’euros, sauf indication contraire) >>>> 100 | 1e5 | EUR
En millions d’euros >>>> 100 | 1e8 | EUR
en milliards d'euros >>>> 100 | 1e11 | EUR
Chiffre d'affaires hors taxes (en M€) >>>> 100 | 1e8 | EUR
(en Md€) >>>> 100 | 1e11 | EUR
En millions de dollars >>>> 100 | 1e8 | ?
en billions d'euros >>>> 100 | x
centaines de milliers d'euros >>>> 100 | x
(In migliaia di Euro) >>>> 100 | 1e5 | EUR
(milioni di euro) >>>> 100 | 1e8 | EUR
miliardi di euro >>>> 100 | 1e11 | EUR
€/migliaia >>>> 100 | 1e5 | EUR
Euro/000 >>>> 100 | 1e5 | EUR
Importi in migliaia di euro, salvo diversa indicazione >>>> 100 | 1e5 | EUR
Miles de euros >>>> 100 | 1e5 | EUR
Cifras en miles de euros, salvo indicación contraria >>>> 100 | 1e5 | EUR
Millones de euros >>>> 100 | 1e8 | EUR
en miles de millones de euros >>>> 100 | 1e11 | EUR
Millones de dólares estadounidenses >>>> 100 | 1e8 | USD
billones de pesos >>>> 100 | x
Valores expressos em milhares de euros >>>> 100 | 1e5 | EUR
Em milhões de reais >>>> 100 | 1e8 | BRL
mil milhões de euros >>>> 100 | 1e11 | EUR
Em R$ mil >>>> 100 | 1e5 | BRL
w tys. zł, o ile nie podano inaczej >>>> 100 | 1e5 | PLN
(wszystkie dane w tysiącach złotych) >>>> 100 | 1e5 | PLN
dane w mln PLN >>>> 100 | 1e8 | PLN
mld zł >>>> 100 | 1e11 | PLN
w złotych >>>> 100 | 100 | PLN
Belopp i tkr om inte annat anges >>>> 100 | 1e5 | ?
Mkr >>>> 100 | 1e8 | ?
Mdkr >>>> 100 | 1e11 | ?
(miljoner kronor) >>>> 100 | 1e8 | SEK
TSEK >>>> 100 | 1e5 | SEK
MSEK om ej annat anges >>>> 100 | 1e8 | SEK
Beløp i 1.000 kr. >>>> 100 | 1e5 | ?
(Tall i mill. NOK) >>>> 100 | 1e8 | NOK
NOK mill. >>>> 100 | 1e8 | NOK
i 1 000 NOK >>>> 100 | 1e5 | NOK
Beløp i hele tusen kroner >>>> 100 | 1e5 | ?
t.kr. >>>> 100 | 1e5 | ?
DKKt >>>> 100 | 1e5 | DKK
DKK mio. >>>> 100 | 1e8 | DKK
DKK mia. >>>> 100 | 1e11 | DKK
tuhatta euroa >>>> 100 | 1e5 | EUR
milj. euroa, ellei toisin mainita >>>> 100 | 1e8 | EUR
Miljoonaa euroa >>>> 100 | 1e8 | EUR
bedragen x € 1.000 >>>> 100 | 1e5 | EUR
(x € 1 miljoen) >>>> 100 | 1e8 | EUR
in duizenden euro's, tenzij anders vermeld >>>> 100 | 1e5 | EUR
miljard euro >>>> 100 | 1e11 | EUR
in Tausend Euro, soweit nicht anders angegeben >>>> 100 | 1e5 | EUR
Angaben in T€ >>>> 100 | 1e5 | EUR
tEUR >>>> 100 | 1e5 | EUR
Hunderttausend Euro >>>> 100 | x
(1 000 €) >>>> 100 | x
tis. Kč >>>> 100 | x
mil. Kč >>>> 100 | x
ezer Ft >>>> 100 | x
mii lei >>>> 100 | x
χιλιάδες ευρώ >>>> 100 | x
тыс. руб. >>>> 100 | x
en millions d'euros >>>> 1,234 | x
en millions d'euros >>>> 12,5 | 12500000 | EUR
in migliaia di euro >>>> 1.234 | x
Miles driven ($) >>>> 100 | 100 | ?
"""

LANGUAGES["language-row"] = """
(en millions d'euros) >> Chiffre d'affaires >> 5 | 5e6 | EUR
(en millions d'euros) >> Résultat par action >> 5 | x
(en millions d'euros) >> Résultat dilué >> 5 | x
(en millions d'euros) >> Résultat de base >> 5 | x
(en millions d'euros) >> Nombre d'actions >> 5 | x
(en millions d'euros) >> Taux d'imposition >> 5 | x
(en millions d'euros) >> Dette nette (en milliards d'euros) >> 5 | 5e9 | EUR
(en milliers d'euros, sauf données par action) >> Résultat par action >> 3,30 | 3.3 | EUR
(en milliers d'euros, sauf données par action) >> Résultat net >> 330 | 330000 | EUR
(valori in milioni di Euro, eccetto utile per azione) >> Utile per azione >> 0,31 | 0.31 | EUR
milioni di euro >> Utile per azione >> 5 | x
milioni di euro >> Numero di azioni >> 5 | x
Millones de euros >> Beneficio por acción >> 5 | x
Em milhões de reais, exceto lucro por ação >> Lucro por ação >> 1,25 | 1.25 | BRL
tys. zł z wyjątkiem zysku na akcję >> Zysk na akcję >> 1,25 | 1.25 | PLN
w mln zł >> Liczba akcji >> 5 | x
w mln zł >> Podstawowy >> 5 | x
in milhares de euros >> Resultado básico por acção (Euros) >> 5 | x
Mkr >> Resultat per aktie >> 5 | x
Mkr >> Efter utspädning >> 5 | x
mill. NOK >> Resultat per aksje >> 5 | x
DKK mio. >> Resultat pr. aktie >> 5 | x
Mio. EUR außer Ergebnis je Aktie >> Ergebnis je Aktie >> 1,25 | 1.25 | EUR
in Mio. € >> Mitarbeiter >> 5 | x
€ miljoen >> Winst per aandeel >> 5 | x
milj. euroa >> Osakekohtainen tulos >> 5 | x
"""

LANGUAGES["language-amount"] = """
12,5 millions d'euros | 12500000 | EUR
3,2 Md€ | 3.2e9 | EUR
5 billions d'euros | x
5 milioni di euro | 5e6 | EUR
5 miles de millones de euros | 5e9 | EUR
5 mil milhões de euros | 5e9 | EUR
R$ 5 milhões | 5e6 | BRL
R$ 5 mi | x
500 tys. zł | 5e5 | PLN
1,5 miljoner kronor | 1.5e6 | SEK
12,5 mkr | 12500000 | ?
NOK 5 mill. | 5e6 | NOK
DKK 5 mia. | 5e9 | DKK
DKK 5t | x
5 miljoen euro | 5e6 | EUR
5 miljoonaa euroa | 5e6 | EUR
1.234 millones | x
5 miles | x
506 -645 | x
506 - 645 | 506..645
"""


def plain(number: str) -> str:
    text = f"{Decimal(number):f}"
    return text.rstrip("0").rstrip(".") if "." in text else text


def expect(answer: str, currency: str) -> dict | None:
    if answer == "x":
        return None
    approximate = answer.startswith("~")
    answer = answer.removeprefix("~")
    kind = "percent" if "%" in answer else "amount"
    ends = [plain(end) for end in answer.replace("%", "").split("..")]
    return {
        "low": ends[0], "high": ends[-1], "kind": kind,
        "currency": None if currency in "-?" else currency,
        "currency_open": currency == "?", "approximate": approximate,
    }


def build(source: dict[str, str]) -> list[dict]:
    rows = []
    for category, block in source.items():
        for i, line in enumerate(block.strip("\n").split("\n"), 1):
            text, answer, *rest = line.split(" | ") if line != " | x" else ("", "x")
            case: dict = {"id": f"{category}-{i:03}", "category": category}
            if ">>" in text:
                header, label, text = text.replace(">>>>", ">> >>").split(">>")
                case["header"] = header.strip()
                if label.strip():
                    case["label"] = label.strip()
                text = text.strip()
            if " :: " in text:
                case["default_currency"], text = text.split(" :: ")
            case["text"] = text
            case["expect"] = expect(answer, rest[0] if rest else "-")
            rows.append(case)
    return rows


if __name__ == "__main__":
    for name, source in (
        ("corpus.jsonl", CASES), ("filings.jsonl", FILINGS), ("review.jsonl", REVIEW),
        ("languages.jsonl", LANGUAGES),
    ):
        cases = build(source)
        keys = [tuple(c.get(k) for k in ("text", "header", "label", "default_currency"))
                for c in cases]
        repeated = {k for k in keys if keys.count(k) > 1}
        assert not repeated, repeated
        out = Path(__file__).with_name(name)
        lines = [json.dumps(c, ensure_ascii=False) for c in cases]
        out.write_text("\n".join(lines) + "\n", encoding="utf-8", newline="\n")
        print(f"{name}: {len(cases)} cases in {len(source)} categories")
