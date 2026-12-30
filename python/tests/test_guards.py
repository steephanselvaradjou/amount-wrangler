"""Lists that look for readings that are wrong without saying so, not for exact answers.

A unit that is misspelt must never pass for no scale, and a row that may not be money must never
be scaled at full confidence.
"""

import itertools

import pytest

from amount_wrangler import AmountError, detect_scale, diagnose

UNITS = {
    3: "1000s | 1,000s | 1000's | thousnds | Thosand | thsnds | Thou | thous | ths | K's",
    4: "10,000s | 10000s",
    5: "Lkhs | Lkh | Lahks | Laks | Lakhss | lks | Lacks",
    6: "Millon | Milions | Mllion | mil | mln | mlns | mns | mm | MM | illions | M's | 1,000,000s",
    7: "Crroes | Crors | Croers | Crs. | crs",
    9: "Billon | Bilions | bln | blns | bns | bil",
}
SHAPES = [
    "({c} {u})", "{c} {u}", "{c}{u}", "{u} of {c}", "{u} {c}", "Revenue ({c}) {u}",
    "Revenue ({c}), {u}", "{u}, {c}", "({c}) ({u})", "Revenue {c} ({u})", "{u} ({c})",
    "Amounts in {c} {u}", "Amounts in {u} ({c})", "({c}, {u})", "{c} - {u}", "{c}: {u}",
    "Revenue {u} {c}", "Revenue in {c}, {u}", "{c} {u} (audited)", "FY25 ({c}) {u}", "{u} - {c}",
]
#: Ratios, rates, prices and the like, most without the word "ratio".
NOT_MONEY = """
    Debt/Equity | Debt / Equity | Debt-equity | Debt-to-equity | Debt to equity | Debt equity |
    Debt:Equity | Net debt to EBITDA | Net debt/EBITDA | Net Debt / Adj. EBITDA |
    Total debt to total assets | Debt to assets | Debt to capital | Equity to assets |
    Loan to value | Loan-to-value | Loan to deposit | Loans to deposits | Credit to deposit |
    Cost to income | Cost/Income | Cost-income | Price to earnings | Price/Earnings |
    Price to book | Price/Book value | Price to sales | EV to EBITDA | EV/EBITDA | EV to sales |
    Market cap to sales | Capex to sales | Capex/Sales | Capex to depreciation | Opex to sales |
    Opex/revenue | Net working capital to sales | Cash to current liabilities |
    Current assets to current liabilities | Current assets/current liabilities |
    Dividend payout | Dividend pay-out | Payout | Dividend cover | Interest cover |
    Debt service cover | Asset cover | Fixed charge cover | Gearing | Net gearing |
    Gross margin | Net interest margin | Contribution margin | EBITDA margin | Net margin |
    Adjusted operating margin | Gross profit margin | PAT margin | Net profit margin % |
    Interest spread | Net interest spread | Cost of capital | Weighted average cost of capital |
    Cost of equity | Cost of debt | Cost of funds | Cost of borrowing | Capital adequacy |
    Capital adequacy (Basel III) | Credit rating | Asset turns | Inventory turns |
    Asset turnover | Receivables turnover | Share price | Closing share price | Exercise price |
    Weighted average exercise price | Average selling price | Average cost per unit |
    Revenue per passenger | Cost per click | Revenue per available seat | Sales per outlet |
    Gross profit per order | Revenue change | Sales increase | Revenue YoY | Sales, YoY |
    Revenue variance | Revenue mix | Segment mix | Revenue share | Tax incidence |
    Return on capital | Return on capital employed | Return on net worth | Return on sales |
    Equity multiplier | Interest burden | Tax burden | Operating leverage |
    Debt maturity (years) | Average loan tenor | Average loan life |
    Gross NPA to gross advances | Provisions to loans | Provisions / gross loans |
    Bad debts to sales | R&D to sales | R&D as a share of sales |
    Tax as a proportion of profit | Free cash flow conversion | Cash conversion |
    Free cash flow yield | Earnings yield | Net debt / equity (times) | Debt over EBITDA |
    Sales to working capital | Income tax to profit before tax | Liabilities to equity |
    Total liabilities/total equity | Net assets value per share | Interest expense to revenue |
    Current liabilities to net worth | Fixed assets to net worth | EBIT/Interest |
    EBITDA/Interest | EBITDA to interest expense | FFO to debt | FFO/debt | CFO/PAT |
    CFO to EBITDA | Debt/EBITDA (x) | Equity/Assets | Trade receivables to revenue |
    Net sales to inventory | Revenue per ton | Discount rate | Sales return rate | Inflation |
    Loan loss coverage | Expenses to sales | Price/cash flow | Price to cash flow |
    Enterprise value/EBITDA | Net debt-to-capital | Sales per employee | Stock turns |
    Operating cash flow/sales | Loan-to-deposit | Return on investment | Tax/PBT |
    Net interest cover | Capital intensity | Wages to sales | Staff costs/revenue |
    Staff costs to revenue | A&P/Sales | Same-store sales growth | Like-for-like sales growth |
    Revenue CAGR | Hedge ratio | Dividend rate | Book to bill | Order book/sales |
    Order book to revenue | Debt to net worth | TOL/TNW |
    Total outside liabilities to tangible net worth | Current assets : current liabilities |
    Equity:Debt | Stock to sales | Goodwill to equity | Net debt vs EBITDA |
    Average basket value | Average order value | Average revenue per account | Cost per hire |
    Net debt divided by EBITDA | Debt as a multiple of EBITDA | Net debt : EBITDA |
    Interest coverage (times) | Net debt (x EBITDA) | Net debt x EBITDA | Provision cover |
    Total debt / Capitalisation | Total debt to capitalisation | Debt to total capitalization |
    Sales efficiency | Sales productivity | Sales density | Capital productivity |
    Expense ratio | Combined ratio | Loss ratio | Solvency margin | Gross profit % |
    Gross profit percentage | Profitability | Effective interest | Tax charge as % of profit |
    Working capital days | Inventory days on hand | Payback | Payback period (years) |
    Weighted average interest | Average interest | Average debt maturity |
    Average cost of debt | Average borrowing cost | Marginal cost of funds | CASA |
    Net worth multiple | EV/Sales | P/B | P/BV | PE | PEG | PAT/Net worth | Bad debt/Sales |
    Advances to deposits | Earnings growth YoY | YoY revenue | Revenue vs last year |
    Sales vs budget
"""
MONEY = """
    Revenue | Net debt | Total equity | Gross profit | Profit before tax |
    Profit/(loss) for the year | Profit / loss for the period | Income tax expense |
    Transfer to capital reserve | Transfer to reserves | Loans to employees |
    Loans to related parties | Loans to subsidiaries | Advances to suppliers |
    Dividends paid to shareholders | Contribution to provident fund |
    Payable to related parties | Depreciation and amortisation | Cost of sales |
    Cost of goods sold | Cost of materials consumed | Cash and cash equivalents |
    Trade and other receivables | Increase in inventories |
    Decrease/(increase) in trade receivables | Changes in working capital |
    Purchase of property, plant and equipment | Margin money deposits | Share capital |
    Share premium | Securities premium | Share of profit of associates | Dividends |
    Finance costs | Interest income | Interest expense | Interest payable |
    Other income/(expense) | Net (loss)/profit | Gain on disposal | Provision for bad debts |
    Deposits from customers | Amounts due to banks | Balance as per books |
    Total as per balance sheet | Insurance claims | Goodwill | Total assets |
    Total equity and liabilities | Capital work-in-progress | Proceeds from issue of shares |
    Repayment of borrowings | Adjustments to profit | Amounts transferred to equity |
    Conversion of debt to equity | Tax paid | Cost of services | Operating expenses |
    Other comprehensive income | Loans and advances | Loans to customers |
    Sales to external customers | Sales to related parties | Interest paid to banks |
    Payments to suppliers | Reclassified to profit or loss | Credited to income |
    Purchase price | Lease liabilities | Net cash from operating activities |
    Capital expenditure | Rent, rates and taxes | Exchange differences |
    Prior period adjustments
"""


def split(block: str) -> list[str]:
    return [name.strip() for name in block.replace("\n", " ").split(" | ")]


@pytest.mark.parametrize("places", UNITS)
@pytest.mark.parametrize("currency", ["₹", "$", "USD"])
def test_an_odd_unit_is_read_or_refused(places, currency):
    silent = []
    for unit, shape in itertools.product(split(UNITS[places]), SHAPES):
        header = shape.format(c=currency, u=unit)
        try:
            scale = detect_scale(header)
        except AmountError:
            continue
        # None is safe: a number that needs the header is refused then.
        if scale is not None and scale.places != places:
            silent.append(header)
    assert not silent


@pytest.mark.parametrize("header", [
    "Great Lakes ($)", "Core earnings ($)", "Billing ($)", "Bill ($)", "MD remuneration (₹)",
    "Arab Bank ($)", "Milton Keynes (£)", "Trade ($)", "H&M's sales ($)", "Class B ($)",
    "Series A, $", "Milan (€)", "Millennium Fund ($)", "Lakshmi Mills (₹)", "Man Group ($)",
])
def test_an_ordinary_word_is_not_a_misspelt_unit(header):
    scale = detect_scale(header)
    assert scale is not None and scale.multiplier == 1


def test_a_row_that_may_not_be_money_is_never_scaled_silently():
    read = {row: diagnose("2.5", scale="(US$ in millions)", label=row).amount
            for row in split(NOT_MONEY)}
    assert not [row for row, amount in read.items() if amount and amount.confidence == 1]


def test_rows_of_money_are_scaled_without_a_note():
    read = {row: diagnose("2.5", scale="(US$ in millions)", label=row).amount
            for row in split(MONEY)}
    assert not [row for row, amount in read.items()
                if not amount or amount.confidence < 1 or amount.value != 2_500_000]
