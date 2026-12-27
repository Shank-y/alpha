"""Specialized beginner entry points retain their canonical module ID."""
import json,textwrap
from pathlib import Path
p=Path(__file__).with_name("catalog.json");rows=json.loads(p.read_text());idx={r["name"]:r for r in rows}
idx["unit-converter"]["presets"]={"temperature-converter":{"value":0,"from_unit":"C","to_unit":"F"},"length-weight-converter":{"value":100,"from_unit":"cm","to_unit":"m"}}
i=idx["sort-filter"]["implementation"];i["input"]["filter_enabled"]=True;i["source"]=i["source"].replace("If n is at least data.minimum","If not data.filter_enabled or n is at least data.minimum")
idx["sort-filter"]["presets"]={"number-sorter":{"filter_enabled":False}}
def body(s):return textwrap.indent(textwrap.dedent(s).strip(),"    ")
def event(state,action,value=None,key="x",expected=None):return {"function":"APP_UPDATE","args":[state,{"action":action,"value":value,"key":key,"params":{},"kind":"button"}],"subset":expected}
def make_app(canonical,alias,config,init,update,view,tests):
    source='Program __MODULE_TITLE__\n'+idx[canonical]["implementation"]["source"]+'\nFunction MODULE_CONFIG returns Map\n    Return __MODULE_CONFIG__\nFunction APP_INIT returns Map\n'+body(init)+'\nFunction APP_UPDATE with state as Map,event as Map returns Map\n'+body(update)+'\nFunction APP_VIEW with state as Map returns Map\n'+body(view)+'\n'
    idx[canonical].setdefault("variants",{})[alias]={"kind":"app","source":source,"input":config,"tests":tests,"result_type":"interactive app","requirements":["Reuses the canonical Alpha function; browser state is local."]}
def screen(nodes):return 'Return {"kind":"column","children":'+nodes+',"style":{"background":"__MODULE_BACKGROUND__","color":"__MODULE_FOREGROUND__","radius":16,"padding":16,"gap":10}}'
make_app("task-manager","todo-list",{"tasks":[{"id":"starter","title":"Learn Alpha","done":False}]} ,
'Return {"tasks":MODULE_CONFIG().tasks,"title":"","next":1,"message":""}', '''
Choose event.action
    When "edit"
        Set state.title to event.value
    When "add"
        If length(trim(state.title)) is 0
            Set state.message to "Enter a task"
        Else
            Set state.tasks to MOD_TASK_MANAGER({"tasks":state.tasks,"id":"new-" plus text(state.next),"action":"add","title":trim(state.title)})
            Set state.title to ""
            Set state.next to state.next plus 1
            Set state.message to "Added"
    When "toggle"
        Set state.tasks to MOD_TASK_MANAGER({"tasks":state.tasks,"id":event.value,"action":"toggle","title":""})
    When "remove"
        Set state.tasks to MOD_TASK_MANAGER({"tasks":state.tasks,"id":event.value,"action":"remove","title":""})
    Otherwise
        Fail "Unknown action"
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"input","key":"title","label":"New task","action":"edit","value":state.title},{"kind":"button","key":"add","label":"Add task","action":"add"}]
For each item in state.tasks
    Let caption is item.title
    If item.done
        Set caption to "Done: " plus caption
    Set nodes to append(nodes,{"kind":"row","children":[{"kind":"button","key":"toggle-" plus item.id,"label":caption,"action":"toggle","payload":item.id},{"kind":"button","key":"remove-" plus item.id,"label":"Remove","action":"remove","payload":item.id}]})
Set nodes to append(nodes,{"kind":"status","text":state.message})
'''+screen("nodes"),[event({"tasks":[],"title":"Read","next":1,"message":""},"add",expected={"tasks":[{"id":"new-1","title":"Read","done":False}]})])
make_app("notes","note-app",{"notes":[{"id":"starter","text":"Write something"}]},"Return {\"notes\":MODULE_CONFIG().notes,\"id\":\"starter\",\"body\":\"\",\"message\":\"\"}",'''
Choose event.action
    When "id"
        Set state.id to event.value
    When "edit"
        Set state.body to event.value
    When "save"
        Assert length(trim(state.id)) is above 0,"Enter note ID"
        Set state.notes to MOD_NOTES({"notes":state.notes,"id":state.id,"body":state.body,"action":"save"})
        Set state.message to "Saved"
    When "remove"
        Set state.notes to MOD_NOTES({"notes":state.notes,"id":event.value,"body":"","action":"remove"})
    Otherwise
        Fail "Unknown action"
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"input","key":"id","label":"Note ID","action":"id","value":state.id},{"kind":"input","key":"body","label":"Note content","action":"edit","input_type":"textarea","value":state.body},{"kind":"button","key":"save","label":"Save note","action":"save"}]
For each note in state.notes
    Set nodes to append(nodes,{"kind":"text","text":note.id plus ": " plus note.text})
    Set nodes to append(nodes,{"kind":"button","key":"remove-" plus note.id,"label":"Delete " plus note.id,"action":"remove","payload":note.id})
Set nodes to append(nodes,{"kind":"status","text":state.message})
'''+screen("nodes"),[event({"notes":[],"id":"one","body":"Hi","message":""},"save",expected={"notes":[{"id":"one","text":"Hi"}]})])
for alias in ["survey-page","poll-app"]:
    make_app("survey",alias,{"options":["Option A","Option B"]},'Return {"answers":[],"counts":MOD_SURVEY({"options":MODULE_CONFIG().options,"answers":[]})}', '''
Set state.answers to append(state.answers,event.value)
Set state.counts to MOD_SURVEY({"options":MODULE_CONFIG().options,"answers":state.answers})
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__}]
For each i in range(0,length(MODULE_CONFIG().options))
    Let option is MODULE_CONFIG().options[i]
    Set nodes to append(nodes,{"kind":"button","key":"option-" plus text(i),"label":option,"action":"vote","payload":option})
    Set nodes to append(nodes,{"kind":"text","text":option plus ": " plus text(state.counts[option])})
'''+screen("nodes"),[event({"answers":[],"counts":{"Option A":0,"Option B":0}},"vote","Option A",expected={"counts":{"Option A":1,"Option B":0}})])
make_app("shopping-cart","cart-app",{"products":[{"sku":"A","name":"Notebook","price":20},{"sku":"B","name":"Pen","price":10}]},"Return {\"items\":[],\"total\":0}",'''
Let selected is nothing
For each offer in MODULE_CONFIG().products
    If offer.sku is event.value
        Set selected to {"sku":offer.sku,"price":offer.price,"qty":1}
Assert selected is not nothing,"Unknown product"
Return MOD_SHOPPING_CART({"cart":state.items,"item":selected,"action":event.action})
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__}]
For each item in MODULE_CONFIG().products
    Set nodes to append(nodes,{"kind":"button","key":"add-" plus item.sku,"label":"Add " plus item.name,"action":"add","payload":item.sku})
For each item in state.items
    Set nodes to append(nodes,{"kind":"row","children":[{"kind":"text","text":item.sku plus " × " plus text(item.qty)},{"kind":"button","key":"remove-" plus item.sku,"label":"Remove","action":"remove","payload":item.sku}]})
Set nodes to append(nodes,{"kind":"heading","text":"Total " plus text(state.total)})
'''+screen("nodes"),[event({"items":[],"total":0},"add","A",expected={"total":20,"items":[{"sku":"A","price":20,"qty":1}]})])
make_app("expense-tracker","expense-app",{"expenses":[{"category":"Food","amount":20}]},"Return {\"expenses\":MODULE_CONFIG().expenses,\"category\":\"Food\",\"amount\":\"0\",\"message\":\"\"}",'''
Choose event.action
    When "category"
        Set state.category to event.value
    When "amount"
        Set state.amount to event.value
    When "add"
        Let amount_text is state.amount
        If length(amount_text) is 0 or length(amount_text) is above 10
            Set state.message to "Invalid amount"
            Return state
        For each c in amount_text
            If not contains("0123456789",c)
                Set state.message to "Enter whole units"
                Return state
        Set state.expenses to append(state.expenses,{"category":state.category,"amount":integer(amount_text)})
        Set state.message to "Added"
    Otherwise
        Fail "Unknown action"
Return state
''','''
Let totals is MOD_EXPENSE_TRACKER({"expenses":state.expenses})
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"input","key":"category","label":"Category","action":"category","value":state.category},{"kind":"input","key":"amount","label":"Amount","action":"amount","value":state.amount},{"kind":"button","key":"add","label":"Add expense","action":"add"},{"kind":"heading","text":"Total " plus text(totals.total)},{"kind":"text","text":text(totals.categories)}]
'''+screen("nodes"),[event({"expenses":[],"category":"Food","amount":"15","message":""},"add",expected={"expenses":[{"category":"Food","amount":15}]})])
# Dedicated nested module variant for a real full-stack inventory project.
demo=Path("examples/inventory-app")
files={f:(demo/f).read_text() for f in ["client.alpha","client.api.json","server.alpha","server.json","host.json","seed.alpha"]}
files["README.md"]="This is the existing tested Stockroom Alpha app. Create empty inventory.sqlite and sessions.sqlite in this new folder. Set ALPHA_INVENTORY_MANAGER_HASH and ALPHA_INVENTORY_VIEWER_HASH via alpha server hash-password (stdin). Run alpha database migrate host.json inventory-v1; alpha run seed.alpha --host-policy host.json; alpha app build core client.alpha PATH_TO_WASM inventory.html --api client.api.json; alpha server serve core server.alpha server.json 127.0.0.1:8765. Fictional local data only; no deployment."
idx["inventory"].setdefault("variants",{})["mini-inventory"]={"kind":"bundle","source":files["server.alpha"],"files":files,"input":{},"tests":[{"function":"reply","args":[200,{"demo":True}],"expected":{"status":200,"body":{"demo":True}}}],"result_type":"full-stack project directory","requirements":["Actual previously verified Stockroom frontend, password sessions, SQLite, reports. Set explicit local credential hashes."]}
def backend_variant(canonical,alias,record):
    # Distinct generic data service with durable exact named SQL grants.
    fields=("title","body") if record=="blog" else ("title","status")
    table="module_"+record
    server=f'''Program "Modular {record} API"
Function list_records with request as Map returns Map
    Return {{"status":200,"body":host_db_query("list",[])}}
Function save_record with request as Map returns Map
    Let data is request.body
    Assert length(data.id) is above 0 and length(data.title) is above 0,"Missing fields"
    Let result is host_db_execute("save",[data.id,data.title,data.{fields[1]}])
    Return {{"status":200,"body":{{"saved":result}}}}
Function delete_record with request as Map returns Map
    Return {{"status":200,"body":{{"deleted":host_db_execute("delete",[request.body.id])}}}}
Function health_result returns Map
    Return {{"status":200,"body":"{record} ready"}}
'''
    schema={"record":{"id":"TEXT","title":"TEXT",fields[1]:"TEXT"}}
    cfg={"routes":[{"method":"GET","path":"/records","handler":"list_records","host_policy":"host.json","roles":["editor"]},{"method":"POST","path":"/records","handler":"save_record","host_policy":"host.json","roles":["editor"],"body_schema":schema},{"method":"DELETE","path":"/records","handler":"delete_record","host_policy":"host.json","roles":["editor"],"body_schema":{"record":{"id":"TEXT"}}}],"identities":[{"id":"editor","role":"editor","bearer_env":"ALPHA_MODULE_EDITOR_KEY"}]}
    policy={"migrations":[{"alias":"v1","path":"records.sqlite","statements":[f"CREATE TABLE {table}(id TEXT PRIMARY KEY,title TEXT NOT NULL,{fields[1]} TEXT NOT NULL)"]}],"database":[{"alias":"list","path":"records.sqlite","mode":"query","sql":f"SELECT id,title,{fields[1]} FROM {table} ORDER BY id LIMIT 100"},{"alias":"save","path":"records.sqlite","mode":"execute","sql":f"INSERT INTO {table}(id,title,{fields[1]}) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET title=excluded.title,{fields[1]}=excluded.{fields[1]}"},{"alias":"delete","path":"records.sqlite","mode":"execute","sql":f"DELETE FROM {table} WHERE id=?1"}]}
    files={"server.alpha":server,"server.json":json.dumps(cfg,indent=2),"host.json":json.dumps(policy,indent=2),"README.md":"Create empty records.sqlite; alpha database migrate host.json v1. Configure an operator-owned ALPHA_MODULE_EDITOR_KEY; run alpha server serve core server.alpha server.json 127.0.0.1:8080. GET/POST/DELETE /records with explicit editor bearer. Data is persistent SQLite, no external service."}
    idx[canonical].setdefault("variants",{})[alias]={"kind":"bundle","source":server,"input":{},"files":files,"tests":[{"function":"health_result","args":[],"expected":{"status":200,"body":record+" ready"}}],"result_type":"persistent local API","requirements":["Actual named SQLite statements, explicit editor credential and local server."]}
backend_variant("task-manager","todo-api","todo")
backend_variant("blog","blog-crud","blog")
p.write_text(json.dumps(rows,ensure_ascii=False,indent=2)+"\n")
