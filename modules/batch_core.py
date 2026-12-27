"""Pre-written pure Alpha functions for foundational calculators and learners."""
import json,textwrap
from pathlib import Path
p=Path(__file__).with_name("catalog.json")
rows=json.loads(p.read_text())
index={r['name']:r for r in rows}
def add(name,config,expected,body,preferred=False):
    fn="MOD_"+name.upper().replace("-","_")
    source=f'Function {fn} with data as Map returns Any\n'+textwrap.indent(textwrap.dedent(body).strip(),"    ")+"\n"
    i={'kind':'logic','function':fn,'source':source,'input':config,'expected':expected,'result_type':type(expected).__name__,'requirements':[]}
    if preferred:i['preferred']='app'
    index[name]['implementation']=i
add("calculator",{"a":12.0,"b":3.0,"operation":"divide"},4,'''
Choose data.operation
    When "add"
        Return data.a plus data.b
    When "subtract"
        Return data.a minus data.b
    When "multiply"
        Return data.a times data.b
    When "divide"
        Assert data.b is not 0, "Cannot divide by zero"
        Return data.a / data.b
    When "power"
        Return power(data.a,data.b)
    Otherwise
        Fail "Choose add, subtract, multiply, divide or power"
''',True)
add("unit-converter",{"value":100,"from_unit":"cm","to_unit":"m"},1,'''
Let factors is {"mm":0.001,"cm":0.01,"m":1,"km":1000,"g":0.001,"kg":1,"lb":0.45359237}
Let groups is {"mm":"length","cm":"length","m":"length","km":"length","g":"mass","kg":"mass","lb":"mass"}
If contains("CFK",data.from_unit) and contains("CFK",data.to_unit) and length(data.from_unit) is 1 and length(data.to_unit) is 1
    Let celsius is data.value
    If data.from_unit is "F"
        Set celsius to (data.value minus 32) times 5 / 9
    Else if data.from_unit is "K"
        Set celsius to data.value minus 273.15
    Assert celsius is at least -273.15, "Below absolute zero"
    Choose data.to_unit
        When "F"
            Return celsius times 9 / 5 plus 32
        When "K"
            Return celsius plus 273.15
        Otherwise
            Return celsius
Assert contains(groups,data.from_unit) and contains(groups,data.to_unit), "Unsupported units"
Assert groups[data.from_unit] is groups[data.to_unit], "Incompatible units"
Return data.value times factors[data.from_unit] / factors[data.to_unit]
''',True)
add("currency-converter",{"amount":10,"rate":83},830,'''
Assert data.amount is at least 0 and data.rate is above 0, "Invalid sample conversion rate"
Return data.amount times data.rate
''',True)
add("tax-calculator",{"amount":100,"rate":18}, {"tax":18,"total":118},'''
Assert data.amount is at least 0 and data.rate is at least 0, "Invalid amount or rate"
Let tax is data.amount times data.rate / 100
Return {"tax":tax,"total":data.amount plus tax}
''',True)
add("emi-calculator",{"principal":12000,"annual_rate":0,"months":12},1000,'''
Assert data.principal is above 0 and data.months is above 0 and data.months is at most 600 and data.annual_rate is at least 0, "Invalid loan parameters"
If data.annual_rate is 0
    Return data.principal / data.months
Let rate is data.annual_rate / 1200
Let factor is power(1 plus rate,data.months)
Return data.principal times rate times factor / (factor minus 1)
''',True)
add("percentage",{"amount":200,"percent":15},30,'Return data.amount times data.percent / 100',True)
add("date-difference",{"from_date":"2026-01-01","to_date":"2026-01-11"},10,'Return date_op("days_between",data.from_date,data.to_date)',True)
add("bill-splitter",{"bill":1000,"tip_percent":10,"people":4},275,'''
Assert data.bill is at least 0 and data.tip_percent is at least 0 and data.people is above 0, "Invalid amount or people"
Return (data.bill plus data.bill times data.tip_percent / 100) / data.people
''',True)
add("statistics",{"values":[4,2,6]},{"mean":4,"median":4,"min":2,"max":6},'''
Assert length(data.values) is above 0,"Empty input"
Let ordered is sort(data.values)
Return {"mean":sum(ordered) / length(ordered),"median":stats("median",ordered,nothing),"min":ordered[0],"max":ordered[length(ordered) minus 1]}
''')
add("grade-calculator",{"score":85},"B",'''
Assert data.score is at least 0 and data.score is at most 100,"Score out of range"
If data.score is at least 90 return "A"
If data.score is at least 80 return "B"
If data.score is at least 70 return "C"
If data.score is at least 60 return "D"
Return "F"
''',True)
add("pricing-discounts",{"price":100,"quantity":3,"discount":10,"tax":0},{"subtotal":300,"discount":30,"total":270},'''
Assert data.price is at least 0 and data.quantity is at least 0 and data.discount is at least 0 and data.discount is at most 100 and data.tax is at least 0, "Invalid pricing"
Let subtotal is data.price times data.quantity
Let discount is subtotal times data.discount / 100
Let net is subtotal minus discount
Return {"subtotal":subtotal,"discount":discount,"total":net plus net times data.tax / 100}
''',True)
add("hello-world",{"message":"Hello World"},"Hello World",'Return data.message')
add("greeting",{"name":"Alpha"},"Hello, Alpha!",'Return "Hello, " plus trim(data.name) plus "!"',True)
add("sum-two",{"a":7,"b":3},10,'Return data.a plus data.b',True)
add("even-odd",{"value":7},"odd",'''
If data.value modulo 2 is 0 return "even"
Return "odd"
''',True)
add("largest-three",{"a":5,"b":7,"c":3},7,'''
Let greatest is data.a
If data.b is above greatest
    Set greatest to data.b
If data.c is above greatest
    Set greatest to data.c
Return greatest
''',True)
add("multiplication-table",{"value":3,"count":4},[3,6,9,12],'''
Assert data.count is at least 0 and data.count is at most 100,"Too many rows"
Let rows is []
For each n in range(1,data.count plus 1)
    Set rows to append(rows,data.value times n)
Return rows
''',True)
add("factorial",{"value":6},720,'''
Assert data.value is at least 0 and data.value is at most 20,"Choose 0 to 20"
Let result is 1
For each n in range(1,data.value plus 1)
    Set result to result times n
Return result
''',True)
add("fibonacci",{"count":7},[0,1,1,2,3,5,8],'''
Assert data.count is at least 0 and data.count is at most 90,"Choose count 0 to 90"
Let a is 0
Let b is 1
Let rows is []
Repeat data.count times
    Set rows to append(rows,a)
    Let next_value is a plus b
    Set a to b
    Set b to next_value
Return rows
''',True)
add("prime-checker",{"value":29},True,'''
If data.value is below 2 return false
Assert data.value is at most 100000000,"Input too large"
Let divisor is 2
While divisor times divisor is at most data.value
    If data.value modulo divisor is 0 return false
    Add 1 to divisor
Return true
''',True)
add("fizzbuzz",{"count":5},["1","2","Fizz","4","Buzz"],'''
Assert data.count is at least 0 and data.count is at most 1000,"Count limit"
Let result is []
For each n in range(1,data.count plus 1)
    Let cell is ""
    If n modulo 3 is 0
        Set cell to cell plus "Fizz"
    If n modulo 5 is 0
        Set cell to cell plus "Buzz"
    If cell is ""
        Set cell to text(n)
    Set result to append(result,cell)
Return result
''',True)
add("age-calculator",{"birth_year":2000,"birth_month":5,"birth_day":15,"as_of_year":2026,"as_of_month":4,"as_of_day":12},25,'''
Assert data.birth_year is at most data.as_of_year and data.birth_month is at least 1 and data.birth_month is at most 12 and data.as_of_month is at least 1 and data.as_of_month is at most 12 and data.birth_day is at least 1 and data.birth_day is at most 31 and data.as_of_day is at least 1 and data.as_of_day is at most 31,"Invalid date fields"
Let years is data.as_of_year minus data.birth_year
If data.as_of_month is below data.birth_month or (data.as_of_month is data.birth_month and data.as_of_day is below data.birth_day)
    Set years to years minus 1
Assert years is at least 0,"Birth in future"
Return years
''',True)
add("bmi-calculator",{"mass_kg":64,"height_m":1.6},25,'''
Assert data.mass_kg is above 0 and data.height_m is above 0,"Enter positive mass and height"
Return round(data.mass_kg / (data.height_m times data.height_m) times 10) / 10
''',True)
add("tip-calculator",{"bill":100,"percent":15},{"tip":15,"total":115},'''
Assert data.bill is at least 0 and data.percent is at least 0,"Invalid bill or tip"
Let tip is data.bill times data.percent / 100
Return {"tip":tip,"total":data.bill plus tip}
''',True)
add("simple-interest",{"principal":1000,"rate":5,"years":2},100,'''
Assert data.principal is at least 0 and data.rate is at least 0 and data.years is at least 0,"Invalid interest parameters"
Return data.principal times data.rate times data.years / 100
''',True)
add("palindrome",{"value":"Never odd or even"},True,'''
Let clean is ""
For each c in lowercase(data.value)
    If contains("abcdefghijklmnopqrstuvwxyz0123456789",c)
        Set clean to clean plus c
Return clean is reverse(clean)
''',True)
add("reverse-text",{"value":"Alpha"},"ahplA",'Return reverse(data.value)',True)
add("vowel-counter",{"value":"Alpha"} ,2,'''
Let count is 0
For each c in lowercase(data.value)
    If contains("aeiou",c)
        Add 1 to count
Return count
''',True)
add("word-counter",{"value":"One  two\tthree"},3,'''
Let count is 0
Let inside is false
For each c in data.value
    If length(trim(c)) is 0
        Set inside to false
    Else
        If not inside
            Add 1 to count
        Set inside to true
Return count
''',True)
add("whitespace-cleanup",{"value":"  Alpha   modules  "},"Alpha modules",'''
Let result is ""
Let pending is false
For each ch in data.value
    If length(trim(ch)) is 0
        If result is not ""
            Set pending to true
    Else
        If pending
            Set result to result plus " "
            Set pending to false
        Set result to result plus ch
Return result
''',True)
add("case-converter",{"value":"Alpha","mode":"upper"},"ALPHA",'''
If data.mode is "upper" return uppercase(data.value)
If data.mode is "lower" return lowercase(data.value)
Fail "Choose upper or lower"
''',True)
add("anagram",{"first":"listen","second":"Silent"},True,'''
Let a is []
Let b is []
For each ch in lowercase(data.first)
    If length(trim(ch)) is above 0
        Set a to append(a,ch)
For each ch in lowercase(data.second)
    If length(trim(ch)) is above 0
        Set b to append(b,ch)
Return sort(a) is sort(b)
''',True)
add("password-rules",{"value":"AlphaTest123!"},{"length":True,"upper":True,"lower":True,"digit":True,"symbol":True},'''
Let upper is false
Let lower is false
Let digit is false
Let symbol is false
For each ch in data.value
    If contains("ABCDEFGHIJKLMNOPQRSTUVWXYZ",ch)
        Set upper to true
    Else if contains("abcdefghijklmnopqrstuvwxyz",ch)
        Set lower to true
    Else if contains("0123456789",ch)
        Set digit to true
    Else if length(trim(ch)) is above 0
        Set symbol to true
Return {"length":length(data.value) is at least 12,"upper":upper,"lower":lower,"digit":digit,"symbol":symbol}
''')
add("email-format",{"value":"test@example.org"},True,'''
Let value is trim(data.value)
If value is not data.value or contains(value," ") or length(value) is above 254 return false
Let halves is split(value,"@")
If length(halves) is not 2 return false
If length(halves[0]) is 0 or length(halves[0]) is above 64 return false
Let domain is split(halves[1],".")
If length(domain) is below 2 return false
For each part in domain
    If length(part) is 0 return false
Return true
''',True)
add("caesar-cipher",{"value":"Abc xyz!","shift":3},"Def abc!",'''
Let result is ""
Let lowers is "abcdefghijklmnopqrstuvwxyz"
Let uppers is "ABCDEFGHIJKLMNOPQRSTUVWXYZ"
Let shift is (data.shift modulo 26 plus 26) modulo 26
For each ch in data.value
    If contains(lowers,ch)
        Set result to result plus lowers[(find(lowers,ch) plus shift) modulo 26]
    Else if contains(uppers,ch)
        Set result to result plus uppers[(find(uppers,ch) plus shift) modulo 26]
    Else
        Set result to result plus ch
Return result
''',True)
add("grocery-list",{"items":["rice","milk","rice"]},{"rice":2,"milk":1},'''
Let result is {}
For each name in data.items
    Set result[name] to (get(result,name) or default 0) plus 1
Return result
''')
add("deduplicate",{"values":[3,1,3,2]},[3,1,2],'''
Let result is []
For each item in data.values
    If not contains(result,item)
        Set result to append(result,item)
Return result
''')
add("binary-search",{"values":[1,3,5,7,9],"target":7},3,'''
Let low is 0
Let high is length(data.values) minus 1
While low is at most high
    Let middle is quotient(low plus high,2)
    If data.values[middle] is data.target return middle
    If data.values[middle] is below data.target
        Set low to middle plus 1
    Else
        Set high to middle minus 1
Return -1
''')
add("min-max",{"values":[4,1,9,2]},{"min":1,"max":9},'''
Assert length(data.values) is above 0,"Empty list"
Let sorted is sort(data.values)
Return {"min":sorted[0],"max":sorted[length(sorted) minus 1]}
''')
add("average-calculator",{"values":[2,4,6]},4,'''
Assert length(data.values) is above 0,"Empty list"
Return sum(data.values) / length(data.values)
''')
add("frequency-counter",{"values":["a","b","a","a"]},{"a":3,"b":1},'''
Let counts is {}
For each item in data.values
    Let label is text(item)
    Set counts[label] to (get(counts,label) or default 0) plus 1
Return counts
''')
add("cash-change",{"due":159,"paid":200,"denominations":[20,10,5,2,1]},{"20":2,"1":1},'''
Assert data.paid is at least data.due and data.due is at least 0,"Insufficient cash"
Let rest is data.paid minus data.due
Let result is {}
For each coin in data.denominations
    Assert coin is above 0,"Invalid denomination"
    Let count is quotient(rest,coin)
    If count is above 0
        Set result[text(coin)] to count
        Set rest to rest minus count times coin
Assert rest is 0,"Denominations cannot make exact change"
Return result
''')
add("sort-filter",{"values":[3,1,4,2],"minimum":2},[2,3,4],'''
Let result is []
For each n in sort(data.values)
    If n is at least data.minimum
        Set result to append(result,n)
Return result
''')
add("pagination",{"values":[1,2,3,4,5],"page":2,"size":2},{"rows":[3,4],"total":5,"pages":3},'''
Assert data.page is at least 1 and data.size is above 0 and data.size is at most 1000,"Invalid page"
Let total is length(data.values)
Let offset is (data.page minus 1) times data.size
If offset is above total
    Set offset to total
Let end_pos is offset plus data.size
If end_pos is above total
    Set end_pos to total
Return {"rows":slice(data.values,offset,end_pos),"total":total,"pages":ceil(total / data.size)}
''')
add("search-box",{"values":["Apple","banana","Pineapple"],"query":"apple"},["Apple","Pineapple"],'''
Let result is []
For each item in data.values
    If contains(lowercase(item),lowercase(data.query))
        Set result to append(result,item)
Return result
''',True)
add("data-aggregation",{"rows":[{"category":"a","qty":2},{"category":"a","qty":4},{"category":"b","qty":3}],"group":"category","field":"qty"},{"a":6,"b":3},'''
Let totals is {}
For each row in data.rows
    Let label is text(row[data.group])
    Set totals[label] to (get(totals,label) or default 0) plus row[data.field]
Return totals
''')
add("date-range",{"rows":[{"date":"2026-12-01","qty":2},{"date":"2026-12-27","qty":4}],"start":"2026-12-15","end":"2026-12-31"},[{"date":"2026-12-27","qty":4}],'''
Let result is []
For each row in data.rows
    If row.date is at least data.start and row.date is at most data.end
        Set result to append(result,row)
Return result
''')
add("csv-cleaner",{"rows":[{"name":"  Alpha ","qty":" 3 "},{"name":" Alpha ","qty":"3"}]},[{"name":"Alpha","qty":"3"}],'''
Let clean is []
For each row in data.rows
    Let item is {}
    For each k in row
        Set item[k] to trim(row[k])
    If not contains(clean,item)
        Set clean to append(clean,item)
Return clean
''')
index["calculator"]["implementation"]["choices"]={"operation":["add","subtract","multiply","divide","power"]}
p.write_text(json.dumps(rows,ensure_ascii=False,indent=2)+"\n")
print(sum(r["implementation"] is not None for r in rows),"implemented")
