"""Reusable business logic and presentational components; no service credentials."""
import json,textwrap
from pathlib import Path
p=Path(__file__).with_name("catalog.json")
rows=json.loads(p.read_text());index={r['name']:r for r in rows}
def add(name,config,expected,body,kind="logic",requirements=()):
    fn="MOD_"+name.upper().replace("-","_")
    source=f"Function {fn} with data as Map returns Any\n"+textwrap.indent(textwrap.dedent(body).strip(),"    ")+"\n"
    i={'kind':kind,'function':fn,'source':source,'input':config,'result_type':type(expected).__name__,'requirements':list(requirements)}
    if kind=="logic":i["expected"]=expected
    index[name]['implementation']=i
def view(name,config,body):add(name,config,None,body,"view")
view("app-shell",{"title":"Alpha workspace","body":"Welcome","footer":"Alpha"},'''
Return {"kind":"column","children":[{"kind":"heading","level":1,"text":data.title},{"kind":"section","children":[{"kind":"text","text":data.body}]},{"kind":"text","text":data.footer}],"style":{"gap":16,"padding":20}}
''')
view("sidebar",{"title":"Workspace","links":["Overview","Products","Reports"]},'''
Let children is [{"kind":"heading","text":data.title}]
For each item in data.links
    Set children to append(children,{"kind":"text","text":item})
Return {"kind":"column","children":children,"style":{"background":"#E7F2F0","color":"#163E38","padding":16,"radius":14,"gap":8}}
''')
view("breadcrumbs",{"parts":["Home","Store","Products"]},'Return {"kind":"text","text":join(data.parts," / "),"style":{"font_size":13,"font_weight":600}}')
view("responsive-layout",{"items":["One","Two","Three"],"columns":3},'''
Assert data.columns is at least 1 and data.columns is at most 12,"Invalid column count"
Let children is []
For each item in data.items
    Set children to append(children,{"kind":"text","text":item})
Return {"kind":"column","children":children,"style":{"display":"grid","columns":data.columns,"gap":12,"compact":{"columns":1}}}
''')
view("hero-section",{"title":"Build something useful","subtitle":"Made with Alpha","action":"Explore"},'''
Return {"kind":"section","children":[{"kind":"heading","level":1,"text":data.title,"style":{"font_size":38,"font_weight":800}},{"kind":"text","text":data.subtitle},{"kind":"button","key":"hero-action","label":data.action,"action":"hero-action"}],"style":{"background":"#0F5349","color":"#FFFFFF","padding":24,"radius":18,"gap":12}}
''')
view("footer",{"brand":"Alpha","links":["Privacy","Contact"],"year":2026},'''
Return {"kind":"column","children":[{"kind":"text","text":data.brand plus " · " plus text(data.year)},{"kind":"text","text":join(data.links," / ")}],"style":{"background":"#142B38","color":"#EFF6F5","padding":16,"radius":12}}
''')
view("card-grid",{"cards":[{"title":"Products","detail":"12"},{"title":"Orders","detail":"5"}]},'''
Let children is []
For each item in data.cards
    Set children to append(children,{"kind":"column","children":[{"kind":"heading","text":item.title},{"kind":"text","text":item.detail}],"style":{"background":"#FFFFFF","color":"#163E38","padding":14,"radius":12,"shadow":"soft"}})
Return {"kind":"column","children":children,"style":{"display":"grid","columns":2,"compact":{"columns":1},"gap":10}}
''')
view("feedback-states",{"status":"loading","message":"Fetching data"},'''
Assert contains(["ready","loading","empty","error"],data.status),"Invalid status"
Return {"kind":"status","text":data.message,"status":data.status}
''')
add("form-validation",{"fields":{"name":"Alpha","email":""},"required":["name","email"]},{"ok":False,"missing":["email"]},'''
Let missing is []
For each key_name in data.required
    Let value is get(data.fields,key_name)
    If value is nothing or (typeof(value) is "TEXT" and trim(value) is "")
        Set missing to append(missing,key_name)
Return {"ok":length(missing) is 0,"missing":missing}
''')
add("roles",{"role":"viewer","allowed":["manager","admin"]},False,'Return contains(data.allowed,data.role)',requirements=["UI role check is presentation only; enforce actual permissions on the server."])
add("profile",{"current":{"name":"Alpha","bio":"old"},"name":"Sample","bio":"New bio"},{"name":"Sample","bio":"New bio"},'''
Assert length(trim(data.name)) is above 0 and length(data.name) is at most 80 and length(data.bio) is at most 500,"Invalid profile"
Return merge(data.current,{"name":trim(data.name),"bio":data.bio})
''')
add("account-settings",{"existing":{"theme":"light","locale":"en"},"theme":"dark","locale":"en"},{"theme":"dark","locale":"en"},'''
Assert contains(["light","dark"],data.theme),"Invalid theme"
Return merge(data.existing,{"theme":data.theme,"locale":data.locale})
''')
# General collection reducer: each module supplies its own contract fields,
# validations, and fixture; no arbitrary database writes.
add("crud",{"rows":[{"id":"1","name":"Old"}],"action":"update","record":{"id":"1","name":"New"}},[{"id":"1","name":"New"}],'''
Assert contains(["add","update","delete"],data.action),"Invalid operation"
Let result is []
Let found is false
For each row in data.rows
    If row.id is data.record.id
        Set found to true
        Assert data.action is not "add","Duplicate record"
        If data.action is "update"
            Set result to append(result,data.record)
    Else
        Set result to append(result,row)
If data.action is "add"
    Set result to append(result,data.record)
Else
    Assert found,"Record missing"
Return result
''')
add("record-detail",{"rows":[{"id":"a","name":"Alpha"},{"id":"b","name":"Beta"}],"id":"b"},{"id":"b","name":"Beta"},'''
For each row in data.rows
    If row.id is data.id return row
Return nothing
''')
add("cache",{"entries":{"a":{"value":"cached","expires":100}},"key":"a","now":99},"cached",'''
Let entry is get(data.entries,data.key)
If entry is nothing return nothing
If entry.expires is at most data.now return nothing
Return entry.value
''',requirements=["Explicit caller time; this is a pure cache lookup, not distributed storage."])
view("product-catalog",{"products":[{"sku":"A","name":"Notebook","price":120},{"sku":"B","name":"Pen","price":20}],"query":""},'''
Let cards is []
For each item in data.products
    If contains(lowercase(item.name),lowercase(data.query)) or contains(lowercase(item.sku),lowercase(data.query))
        Set cards to append(cards,{"kind":"column","children":[{"kind":"heading","text":item.name},{"kind":"text","text":item.sku},{"kind":"text","text":text(item.price)}],"style":{"background":"#FFFFFF","color":"#142B38","padding":12,"radius":10}})
Return {"kind":"column","children":cards,"style":{"display":"grid","columns":2,"compact":{"columns":1},"gap":12}}
''')
add("shopping-cart",{"cart":[{"sku":"A","price":20,"qty":2}],"item":{"sku":"A","price":20,"qty":1},"action":"add"},{"items":[{"sku":"A","price":20,"qty":3}],"total":60},'''
Assert contains(["add","remove","set"],data.action) and data.item.qty is above 0 and data.item.price is at least 0,"Invalid cart action"
Let rows is []
Let found is false
For each row in data.cart
    If row.sku is data.item.sku
        Set found to true
        Assert row.price is data.item.price,"Price changed"
        If data.action is "add"
            Set row.qty to row.qty plus data.item.qty
            Set rows to append(rows,row)
        Else if data.action is "set"
            Set row.qty to data.item.qty
            Set rows to append(rows,row)
    Else
        Set rows to append(rows,row)
If not found and data.action is "add"
    Set rows to append(rows,data.item)
Let total is 0
For each row in rows
    Set total to total plus row.qty times row.price
Return {"items":rows,"total":total}
''',requirements=["Validate prices and stock against trusted backend before checkout."])
add("checkout",{"cart":[{"sku":"A","qty":2,"price":50}],"shipping":20,"discount":10},{"subtotal":100,"shipping":20,"discount":10,"total":110},'''
Assert length(data.cart) is above 0 and data.shipping is at least 0 and data.discount is at least 0,"Invalid checkout"
Let subtotal is 0
For each row in data.cart
    Assert row.qty is above 0 and row.price is at least 0,"Invalid item"
    Set subtotal to subtotal plus row.qty times row.price
Assert data.discount is at most subtotal,"Discount exceeds subtotal"
Return {"subtotal":subtotal,"shipping":data.shipping,"discount":data.discount,"total":subtotal plus data.shipping minus data.discount}
''',requirements=["Quote only. No charge, payment authorization, or live order creation."])
add("orders",{"order":{"id":"1","status":"pending"},"next_status":"confirmed"},{"id":"1","status":"confirmed"},'''
Let transitions is {"pending":["confirmed","cancelled"],"confirmed":["shipped","cancelled"],"shipped":["delivered"],"delivered":[],"cancelled":[]}
Assert contains(transitions,data.order.status),"Unknown state"
Assert contains(transitions[data.order.status],data.next_status),"Invalid order transition"
Return merge(data.order,{"status":data.next_status})
''')
add("inventory",{"stock":{"rice":12},"sku":"rice","delta":-3},{"rice":9},'''
Assert data.delta is not 0,"Empty stock movement"
Let before is get(data.stock,data.sku) or default 0
Assert before plus data.delta is at least 0,"Insufficient stock"
Let result is data.stock
Set result[data.sku] to before plus data.delta
Return result
''',requirements=["For concurrent persistent inventory use verified Stockroom transactions; this is reusable checked stock logic."])
add("shipping",{"zone":"remote","weight":3,"base":{"local":40,"remote":80},"per_unit":10},110,'''
Assert contains(data.base,data.zone) and data.weight is above 0 and data.per_unit is at least 0,"Unknown zone or weight"
Return data.base[data.zone] plus data.weight times data.per_unit
''',requirements=["Caller-provided fictional tariffs, not carrier quotes or shipment booking."])
add("returns",{"ordered_qty":5,"returned_qty":1,"request_qty":2,"state":"delivered"},{"eligible":True,"remaining":2},'''
Assert data.request_qty is above 0 and data.returned_qty is at least 0,"Invalid quantity"
Let remaining is data.ordered_qty minus data.returned_qty minus data.request_qty
Return {"eligible":data.state is "delivered" and remaining is at least 0,"remaining":remaining}
''',requirements=["Eligibility calculation only; refunds require a separately authorized payment-provider operation."])
add("invoice",{"number":"INV-1","lines":[{"name":"Notebook","price":20,"qty":3}],"tax_rate":10},{"number":"INV-1","subtotal":60,"tax":6,"total":66},'''
Let subtotal is 0
For each line in data.lines
    Assert line.qty is above 0 and line.price is at least 0,"Invalid invoice line"
    Set subtotal to subtotal plus line.qty times line.price
Assert data.tax_rate is at least 0,"Invalid tax"
Let tax is subtotal times data.tax_rate / 100
Return {"number":data.number,"subtotal":subtotal,"tax":tax,"total":subtotal plus tax}
''',requirements=["Fictional invoice arithmetic; jurisdiction-specific taxes and legal invoice compliance need review."])
add("task-manager",{"tasks":[{"id":"1","title":"Read","done":False}],"id":"1","action":"toggle","title":""},[{"id":"1","title":"Read","done":True}],'''
Let result is []
Let found is false
Assert contains(["add","toggle","remove"],data.action),"Invalid action"
For each item in data.tasks
    If item.id is data.id
        Set found to true
        Assert data.action is not "add","Duplicate task"
        If data.action is "toggle"
            Set item.done to not item.done
            Set result to append(result,item)
    Else
        Set result to append(result,item)
If data.action is "add"
    Assert length(trim(data.title)) is above 0,"Task requires title"
    Set result to append(result,{"id":data.id,"title":data.title,"done":false})
Else
    Assert found,"Task missing"
Return result
''')
add("notes",{"notes":[{"id":"1","text":"old"}],"id":"1","body":"updated","action":"save"},[{"id":"1","text":"updated"}],'''
Assert contains(["save","remove"],data.action),"Invalid note action"
Assert length(data.body) is at most 8000,"Note too large"
Let rows is []
Let found is false
For each row in data.notes
    If row.id is data.id
        Set found to true
        If data.action is "save"
            Set rows to append(rows,{"id":data.id,"text":data.body})
    Else
        Set rows to append(rows,row)
If data.action is "save" and not found
    Set rows to append(rows,{"id":data.id,"text":data.body})
Return rows
''')
add("calendar",{"year":2026,"month":12},{"days":31,"first_weekday":2},'''
Assert data.year is at least 1900 and data.year is at most 9998 and data.month is at least 1 and data.month is at most 12,"Invalid calendar month"
Let m is text(data.month)
If data.month is below 10
    Set m to "0" plus m
Let first is text(data.year) plus "-" plus m plus "-01"
Let next_month is data.month plus 1
Let next_year is data.year
If next_month is 13
    Set next_month to 1
    Add 1 to next_year
Let nm is text(next_month)
If next_month is below 10
    Set nm to "0" plus nm
Let next_date is text(next_year) plus "-" plus nm plus "-01"
Return {"days":date_op("days_between",first,next_date),"first_weekday":date_op("weekday",first,nothing)}
''')
add("booking",{"bookings":[{"start":60,"end":120}],"start":90,"end":150},False,'''
Assert data.start is below data.end,"Booking interval must be positive"
For each slot in data.bookings
    Assert slot.start is below slot.end,"Invalid existing interval"
    If data.start is below slot.end and data.end is above slot.start return false
Return true
''',requirements=["Pure availability check; atomic server transaction required for simultaneous bookings."])
add("customer-management",{"contacts":[{"id":"1","name":"Mira","email":"old@example.org"}],"id":"1","name":"Mira","email":"new@example.org"},[{"id":"1","name":"Mira","email":"new@example.org"}],'''
Assert length(trim(data.name)) is above 0 and contains(data.email,"@"),"Invalid contact"
Let result is []
Let found is false
For each row in data.contacts
    If row.id is data.id
        Set found to true
        Set result to append(result,{"id":data.id,"name":data.name,"email":data.email})
    Else
        Set result to append(result,row)
If not found
    Set result to append(result,{"id":data.id,"name":data.name,"email":data.email})
Return result
''')
add("attendance",{"records":[{"employee":"A","date":"2026-12-01","present":True}],"employee":"A","date":"2026-12-02","present":False},[{"employee":"A","date":"2026-12-01","present":True},{"employee":"A","date":"2026-12-02","present":False}],'''
For each row in data.records
    Assert row.employee is not data.employee or row.date is not data.date,"Duplicate attendance record"
Return append(data.records,{"employee":data.employee,"date":data.date,"present":data.present})
''')
add("expense-tracker",{"expenses":[{"category":"Food","amount":20},{"category":"Travel","amount":30},{"category":"Food","amount":10}]},{"total":60,"categories":{"Food":30,"Travel":30}},'''
Let totals is {}
Let total is 0
For each row in data.expenses
    Assert row.amount is at least 0,"Negative expense"
    Set total to total plus row.amount
    Set totals[row.category] to (get(totals,row.category) or default 0) plus row.amount
Return {"total":total,"categories":totals}
''')
add("project-management",{"tasks":[{"status":"done"},{"status":"todo"},{"status":"doing"}]},{"todo":1,"doing":1,"done":1,"progress":33},'''
Let counts is {"todo":0,"doing":0,"done":0}
For each task in data.tasks
    Assert contains(counts,task.status),"Unknown task state"
    Set counts[task.status] to counts[task.status] plus 1
Let progress is 0
If length(data.tasks) is above 0
    Set progress to round(counts.done times 100 / length(data.tasks))
Return merge(counts,{"progress":progress})
''')
add("survey",{"options":["A","B"],"answers":["A","B","A"]},{"A":2,"B":1},'''
Let totals is {}
For each option in data.options
    Set totals[option] to 0
For each choice in data.answers
    Assert contains(totals,choice),"Invalid option"
    Set totals[choice] to totals[choice] plus 1
Return totals
''')
add("support-tickets",{"ticket":{"id":"T1","status":"open"},"action":"assign","assignee":"agent1"},{"id":"T1","status":"assigned","assignee":"agent1"},'''
Let ticket is data.ticket
Choose data.action
    When "assign"
        Assert ticket.status is "open" and length(data.assignee) is above 0,"Cannot assign"
        Set ticket.status to "assigned"
        Set ticket.assignee to data.assignee
    When "resolve"
        Assert ticket.status is "assigned","Cannot resolve"
        Set ticket.status to "resolved"
    Otherwise
        Fail "Invalid ticket action"
Return ticket
''')
view("kpi-dashboard",{"metrics":[{"label":"Orders","value":16},{"label":"Stock","value":125}]},'''
Let tiles is []
For each m in data.metrics
    Set tiles to append(tiles,{"kind":"column","children":[{"kind":"text","text":m.label},{"kind":"heading","text":text(m.value),"style":{"font_size":30,"font_weight":800}}],"style":{"background":"#FFFFFF","color":"#0C5349","radius":14,"padding":12}})
Return {"kind":"column","children":tiles,"style":{"display":"grid","columns":3,"compact":{"columns":2},"gap":10}}
''')
view("data-table",{"headers":["Name","Qty"],"rows":[["Rice",5],["Pen",2]]},'''
Let headers is []
For each h in data.headers
    Set headers to append(headers,{"kind":"table_header","children":[{"kind":"text","text":h}]})
Let rows is []
For each row in data.rows
    Assert length(row) is length(data.headers),"Row field mismatch"
    Let cells is []
    For each v in row
        Set cells to append(cells,{"kind":"table_cell","children":[{"kind":"text","text":text(v)}]})
    Set rows to append(rows,{"kind":"table_row","children":cells})
Return {"kind":"table","label":"Data table","children":[{"kind":"table_head","children":[{"kind":"table_row","children":headers}]},{"kind":"table_body","children":rows}]}
''')
# actual deterministic native SVG chart generation; rendered as text in generic form; chart data is reusable
view("charts",{"labels":["A","B"],"values":[2,4],"title":"Stock"},'''
Return {"kind":"chart","label":data.title,"labels":data.labels,"values":data.values}
''')
add("audit-history",{"events":[{"actor":"a","action":"created","time":"2026-12-01"}],"actor":"b","action":"updated","time":"2026-12-02"},[{"actor":"a","action":"created","time":"2026-12-01"},{"actor":"b","action":"updated","time":"2026-12-02"}],'''
Assert length(data.actor) is above 0 and length(data.action) is above 0,"Invalid event"
Return append(data.events,{"actor":data.actor,"action":data.action,"time":data.time})
''',requirements=["Append-only value reducer; durable tamper-resistant logging requires an authorized backend."])
view("blog",{"title":"Alpha journal","posts":[{"title":"First post","body":"Hello readers."}]},'''
Let children is [{"kind":"heading","text":data.title}]
For each post in data.posts
    Set children to append(children,{"kind":"section","children":[{"kind":"heading","level":2,"text":post.title},{"kind":"text","text":post.body}],"style":{"padding":12,"gap":6}})
Return {"kind":"column","children":children}
''')
add("comments",{"comments":[{"id":"1","text":"Great"}],"id":"2","message":"Helpful"},[{"id":"1","text":"Great"},{"id":"2","text":"Helpful"}],'''
Assert length(trim(data.message)) is above 0 and length(data.message) is at most 1000,"Invalid comment"
For each c in data.comments
    Assert c.id is not data.id,"Duplicate comment"
Return append(data.comments,{"id":data.id,"text":trim(data.message)})
''')
add("chat",{"messages":[],"sender":"Alpha","message":"Hello!","id":"msg1"},[{"sender":"Alpha","message":"Hello!","id":"msg1"}],'''
Assert length(trim(data.message)) is above 0 and length(data.message) is at most 2000,"Invalid message"
For each message in data.messages
    Assert message.id is not data.id,"Duplicate message"
Return append(data.messages,{"sender":data.sender,"message":data.message,"id":data.id})
''',requirements=["This is the message state reducer; actual realtime transport uses permissioned WebSocket host."])
add("newsletter",{"subscriptions":["a@example.org"],"email":"b@example.org","action":"subscribe"},["a@example.org","b@example.org"],'''
Assert contains(data.email,"@"),"Invalid email format"
If data.action is "subscribe"
    If contains(data.subscriptions,data.email) return data.subscriptions
    Return append(data.subscriptions,data.email)
Assert data.action is "unsubscribe","Invalid subscription action"
Let result is []
For each email in data.subscriptions
    If email is not data.email
        Set result to append(result,email)
Return result
''',requirements=["Explicit opt-in/opt-out data reducer; no actual email sending."])
add("localization",{"translations":{"en":{"hello":"Hello"},"es":{"hello":"Hola"}},"locale":"es","key":"hello","fallback":"en"},"Hola",'''
Let table is get(data.translations,data.locale)
If table is not nothing
    Let message is get(table,data.key)
    If message is not nothing return message
Let fallback is get(data.translations,data.fallback)
If fallback is not nothing
    Return get(fallback,data.key) or default data.key
Return data.key
''')
add("rate-limiter",{"timestamps":[10,20,50],"now":60,"window":40,"limit":2},{"allowed":False,"retained":[20,50]},'''
Assert data.window is above 0 and data.limit is above 0,"Invalid rate limit"
Let retained is []
For each t in data.timestamps
    Assert t is at most data.now,"Future event"
    If t is at least data.now minus data.window
        Set retained to append(retained,t)
Let allowed is length(retained) is below data.limit
If allowed
    Set retained to append(retained,data.now)
Return {"allowed":allowed,"retained":retained}
''',requirements=["Pure window calculation; distributed enforcement needs an atomic shared store."])
add("secrets",{"aliases":["API_TOKEN","DB_URL"],"requested":"API_TOKEN"},True,'''
For each alias_name in data.aliases
    Assert length(alias_name) is above 0,"Missing alias"
    For each c in alias_name
        Assert contains("ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789_",c),"Invalid env alias"
Return contains(data.aliases,data.requested)
''',requirements=["Validates permission alias names only. Secret resolution stays in the caller's host policy."])
add("error-handling",{"ok":False,"value":5,"fallback":0},0,'''
If data.ok return data.value
Return data.fallback
''')
add("monitoring",{"checks":[{"service":"db","ok":True},{"service":"api","ok":False}]},{"ok":False,"failed":["api"]},'''
Let failed is []
For each check_item in data.checks
    If not check_item.ok
        Set failed to append(failed,check_item.service)
Return {"ok":length(failed) is 0,"failed":failed}
''',requirements=["Caller provides actual health results; no network checks unless explicitly granted."])
add("habit-tracker",{"done":["2026-12-01","2026-12-02","2026-12-04"],"date":"2026-12-04"},["2026-12-01","2026-12-02"],'''
Let result is []
For each date_value in data.done
    If date_value is not data.date
        Set result to append(result,date_value)
If not contains(data.done,data.date)
    Set result to append(result,data.date)
Return sort(result)
''')
add("flashcards",{"cards":[{"front":"2+2","back":"4"},{"front":"3+3","back":"6"}],"index":1,"answer":"6"},{"correct":True,"next":0},'''
Assert data.index is at least 0 and data.index is below length(data.cards),"Invalid card"
Return {"correct":lowercase(trim(data.answer)) is lowercase(trim(data.cards[data.index].back)),"next":(data.index plus 1) modulo length(data.cards)}
''')
add("quiz",{"questions":[{"answer":"a"},{"answer":"b"},{"answer":"c"}],"answers":["a","x","c"]},{"correct":2,"total":3},'''
Assert length(data.questions) is length(data.answers),"Answer count mismatch"
Let count is 0
For each i in range(0,length(data.questions))
    If lowercase(trim(data.answers[i])) is lowercase(trim(data.questions[i].answer))
        Add 1 to count
Return {"correct":count,"total":length(data.questions)}
''')
add("random-quote",{"quotes":["Learn","Build","Test"],"seed":4},"Build",'''
Assert length(data.quotes) is above 0,"Empty quotes"
Return data.quotes[(data.seed modulo length(data.quotes) plus length(data.quotes)) modulo length(data.quotes)]
''',requirements=["Seeded selection; not cryptographic randomness."])
add("url-shortener",{"links":{"abc":"https://example.org"},"key":"abc"},"https://example.org",'''
Assert length(data.key) is above 0 and length(data.key) is at most 32,"Invalid short key"
Return get(data.links,data.key)
''',requirements=["Pure lookup; expose via approved HTTP route and persistent database for real short links."])
add("library-lending",{"book":{"id":"B1","available":True},"borrower":"U1","action":"borrow"},{"id":"B1","available":False,"borrower":"U1"},'''
Let book is data.book
If data.action is "borrow"
    Assert book.available and length(data.borrower) is above 0,"Book unavailable"
    Set book.available to false
    Set book.borrower to data.borrower
Else if data.action is "return"
    Assert not book.available and book.borrower is data.borrower,"Invalid return"
    Set book.available to true
    Set book.borrower to ""
Else
    Fail "Unknown action"
Return book
''',requirements=["For concurrent multi-user lending use an atomic persistent backend."])
p.write_text(json.dumps(rows,ensure_ascii=False,indent=2)+"\n")
print(sum(r["implementation"] is not None for r in rows),"implemented")
