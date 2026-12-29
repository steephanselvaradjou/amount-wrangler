import json
import re
from decimal import Decimal as D
from pathlib import Path

import pytest

from amount_wrangler import (
    AmbiguousAmount,
    BasisMismatch,
    CurrencyMismatch,
    MismatchError,
    Scale,
    TypeMismatch,
    diagnose,
    parse_amount,
    strict_mode,
)

pd = pytest.importorskip("pandas")
np = pytest.importorskip("numpy")

from amount_wrangler.pandas import read_column  # noqa: E402


def test_a_statement_column():
    df = pd.DataFrame({
        "Item": ["Revenue", "Finance costs", "Tax", "Basic EPS", "Other income"],
        "FY2025": ["48,213.60", "(1,203.75)", "-", "42.18", "61,2.45"],
    })
    result = read_column(df["FY2025"], "(₹ in crore, except per share data)", labels=df["Item"])
    assert result.values.tolist() == [
        D("482136000000"), D("-12037500000"), None, D("42.18"), None
    ]
    assert (result.currency, result.blank, result.unread) == ("INR", 1, 1)
    assert result.issues.index.tolist() == [4]
    assert result.issues.loc[4, "cell"] == "61,2.45" and result.issues.loc[4, "status"] == "refused"


def test_the_readme_prints_what_it_says(capsys):
    text = (Path(__file__).parent.parent / "README.md").read_text(encoding="utf-8")
    code, output = re.search(
        r"## pandas columns\n\n```python\n(.*?)```\n\n```text\n(.*?)```", text, re.S
    ).groups()
    exec(code, {})
    assert capsys.readouterr().out == output


def test_a_column_reads_as_its_cells_do():
    path = Path(__file__).parent.parent / "benchmark" / "corpus.jsonl"
    cases = [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines()]
    texts = [c["text"] for c in cases]
    result = read_column(pd.Series(texts))
    for text, amount in zip(texts, result.amounts, strict=True):
        assert amount == diagnose(text).amount, text
    assert result.unread + result.blank == result.amounts.isna().sum()


def test_the_name_is_the_header():
    result = read_column(pd.Series(["5.2", "₹45 lakh"], name="Revenue (₹ in crore)"))
    assert result.values.tolist() == [52_000_000, 4_500_000]
    assert result.scale == Scale(10_000_000, "INR") and result.values.name == "Revenue (₹ in crore)"
    assert result.issues["status"].tolist() == ["assumed"]  # it kept its own scale


def test_the_index_is_kept_even_with_repeats():
    column = pd.Series(["1", "x", "3"], index=["b", "b", "a"], name="₹ in lakhs")
    result = read_column(column)
    assert result.values.index.tolist() == ["b", "b", "a"]
    assert result.issues.index.tolist() == ["b"] and result.issues["cell"].tolist() == ["x"]


@pytest.mark.parametrize(("cells", "want"), [
    ([48213.6, None], [D("482136000000"), None]),
    ([1.234, 1e22], [D("12340000"), D(10) ** 29]),
    ([5, -3], [D(50_000_000), D(-30_000_000)]),
    ([D("5.20"), D("0.1")], [D(52_000_000), D(1_000_000)]),
    (np.array([0.1, 2.5], dtype="float32"), [D(1_000_000), D(25_000_000)]),
    (pd.array([1, None], dtype="Int64"), [D(10_000_000), None]),
    (pd.array(["1", None], dtype="string"), [D(10_000_000), None]),
    (pd.Categorical(["1", "2", "1"]), [D(10_000_000), D(20_000_000), D(10_000_000)]),
])
def test_cells_of_every_type(cells, want):
    assert read_column(pd.Series(cells), "₹ in crore").values.tolist() == want


@pytest.mark.parametrize("cell", [True, float("inf"), [1, 2], {"a": 1}, pd.Timestamp("2025-04-01")])
def test_what_is_not_a_number_is_listed(cell):
    result = read_column(pd.Series(["1", cell], dtype=object), "₹ in crore")
    assert result.unread == 1 and result.values.tolist() == [10_000_000, None]


def test_blanks_are_not_zero():
    cells = ["", " ", "-", "—", "nil", "N/A", None, float("nan"), pd.NA, "0"]
    result = read_column(pd.Series(cells, dtype=object), "₹ in crore")
    assert result.values.tolist() == [None] * 9 + [0]
    assert result.blank == 9 and result.issues.empty
    assert "in 4 cells" in result.notes[0]


@pytest.mark.parametrize(("cells", "error", "says"), [
    (["₹5", "$5", "₹6"], CurrencyMismatch, "row 0 is in INR and row 1"),
    (["₹5", "12%"], TypeMismatch, "rows 1"),
    (["₹5 net", "₹5 gross"], BasisMismatch, "gross"),
])
def test_values_never_mix(cells, error, says):
    result = read_column(pd.Series(cells))
    for use in (lambda: result.values, lambda: result.currency):
        with pytest.raises(error, match=says):
            use()
    assert result.amounts.tolist() == [parse_amount(c) for c in cells]


def test_open_currencies():
    assert read_column(pd.Series(["$5", "$6"])).currency is None
    assert read_column(pd.Series(["$5", "USD 6"])).currency == "USD"
    assert read_column(pd.Series(["$5", "6"]), default_currency="USD").currency == "USD"
    partly = read_column(pd.Series(["₹5", "6"]))
    assert partly.values.tolist() == [5, 6]
    assert "no currency stated in 1 cell, though the others state one" in partly.notes
    with strict_mode(), pytest.raises(MismatchError, match="strict"):
        _ = partly.values


def test_percentages_alone_are_fine():
    result = read_column(pd.Series(["12.5%", "25 bps"], name="Growth"))
    assert result.values.tolist() == [D("12.5"), D("0.25")] and result.currency is None


def test_ranges_are_listed():
    result = read_column(pd.Series(["5-6", "7"]), "₹ in crore")
    assert result.values.tolist() == [None, 70_000_000]
    assert result.amounts[0].high == 60_000_000
    assert result.issues["status"].tolist() == ["range"] and result.unread == 0


def test_what_holds_for_every_cell_is_said_once():
    result = read_column(pd.Series(["1", "2"]), "₹ in crore, except per share data")
    assert result.issues.empty and "label=" in result.notes[0]
    plain = read_column(pd.Series(["1", "2"], name="Revenue"))
    assert plain.notes == ("'Revenue' states no scale or currency: numbers are taken as written",)


def test_headers_that_are_not_clear_raise():
    for name in ("Balance (Cr)", "₹ in Lkhs"):
        with pytest.raises(AmbiguousAmount):
            read_column(pd.Series(["1"], name=name))
    with pytest.raises(AmbiguousAmount, match="states no scale"):
        read_column(pd.Series(["1"]), "Revenue")
    # The name says rupees and the table's header crores: one of them is wrong here.
    with pytest.raises(AmbiguousAmount, match="is named"):
        read_column(pd.Series(["42.18"], name="EPS (₹)"), "₹ in crore")
    with pytest.raises(AmbiguousAmount, match="is named"):
        read_column(pd.Series(["1"], name="$ in crore"), "₹ in crore")
    assert read_column(pd.Series(["1"], name="Balance (Cr)"), "₹ in crore").values[0] == 10_000_000


def test_labels():
    column = pd.Series(["1", "2"], index=[1, 2])
    header = "₹ in crore, except per share data"
    assert read_column(column, header, labels="EPS").values.tolist() == [1, 2]
    assert read_column(column, header, labels=["Tax", "EPS"]).values.tolist() == [10_000_000, 2]
    with pytest.raises(ValueError, match="different indexes"):
        read_column(column, header, labels=pd.Series(["Tax", "EPS"]))
    with pytest.raises(ValueError, match="1 labels for 2"):
        read_column(column, header, labels=["Tax"])


def test_wrong_calls_raise():
    for wrong in (["1"], pd.DataFrame({"a": ["1"]})):
        with pytest.raises(TypeError):
            read_column(wrong)
    for settings in (
        {"cr": "x"}, {"decimal_mark": ";"}, {"default_currency": "XXX"}, {"basis": "x"},
    ):
        with pytest.raises(ValueError):
            read_column(pd.Series([], dtype=object), **settings)


def test_an_empty_column():
    result = read_column(pd.Series([], dtype=object, name="₹ in crore"))
    assert result.values.empty and result.issues.empty and result.currency is None


def test_the_input_is_not_changed():
    column = pd.Series(["5.2", "-"], name="₹ in crore")
    before = column.copy()
    read_column(column)
    pd.testing.assert_series_equal(column, before)


def test_values_add_up():
    values = read_column(pd.Series(["1.1", "-", "2.2"]), "₹ in crore").values
    assert values.sum() == 33_000_000 and values.astype(float).sum() == 33_000_000


def test_a_scale_after_what_is_left_out():
    result = read_column(pd.Series(["100"], name="Revenue excluding GST (₹ in crore)"))
    assert result.values.tolist() == [1_000_000_000] and result.issues.empty


def test_rows_that_may_not_be_money_are_named_once():
    labels = ["Revenue", "Bluebirds", "Employees"]
    result = read_column(pd.Series(["1", "2", "3"]), "$ in millions", labels=labels)
    assert result.values.tolist() == [1_000_000, 2_000_000, None]
    assert result.issues.index.tolist() == [2] and result.issues["status"].tolist() == ["unclear"]
    assert "as the header says: 'Bluebirds'" in result.notes[-1]
    assert result.amounts[1].confidence < 1


@pytest.mark.parametrize("name", [
    "Effective interest rate", "% of total", "Debt/Equity", "Price per share", "Employees",
])
def test_a_column_that_is_not_money_is_not_scaled(name):
    with pytest.raises(AmbiguousAmount, match="not an amount of money"):
        read_column(pd.Series(["4.92"], name=name), "(US$ in millions)")
    assert read_column(pd.Series(["4.92"], name="2025"), "(US$ in millions)").values[0] == 4920000
