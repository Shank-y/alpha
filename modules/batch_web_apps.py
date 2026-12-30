"""Pre-authored reusable web apps with real Alpha event handlers and configurable defaults."""
import json,textwrap,re
from pathlib import Path
p=Path(__file__).with_name("catalog.json")
rows=json.loads(p.read_text());index={r["name"]:r for r in rows}
def app(name,config,init,update,view,tests,requirements=()):
    def body(s):return textwrap.indent(textwrap.dedent(s).strip(),"    ")
    source='''Program __MODULE_TITLE__
Function MODULE_CONFIG returns Map
    Return __MODULE_CONFIG__
Function APP_INIT returns Map
'''+body(init)+'''
Function APP_UPDATE with state as Map,event as Map returns Map
'''+body(update)+'''
Function APP_VIEW with state as Map returns Map
'''+body(view)+"\n"
    index[name]["implementation"]={"kind":"app","source":source,"input":config,"tests":tests,"result_type":"interactive app","requirements":list(requirements)}
def event(state,action,value=None,key="x",expected=None):
    return {"function":"APP_UPDATE","args":[state,{"action":action,"value":value,"key":key,"params":{},"kind":"button"}],"subset":expected}
def screen(nodes):
    return 'Return {"kind":"column","children":'+nodes+',"style":{"background":"__MODULE_BACKGROUND__","color":"__MODULE_FOREGROUND__","radius":16,"padding":16,"gap":10}}'
for name in ["navigation-bar","tabs"]:
    config={"pages":[{"title":"Home","content":"Welcome"},{"title":"About","content":"About Alpha"}]}
    init='Return {"selected":0}'
    if name == "tabs":
        config["initial"]=0
        init='Let initial is MODULE_CONFIG().initial\nAssert initial is at least 0 and initial is below length(MODULE_CONFIG().pages),"Invalid starting tab"\nReturn {"selected":initial}'
    app(name,config,init, '''
If event.action is "select"
    Assert event.value is at least 0 and event.value is below length(MODULE_CONFIG().pages),"Invalid page"
    Set state.selected to event.value
Return state
''','''
Let pages is MODULE_CONFIG().pages
Let buttons is []
For each i in range(0,length(pages))
    Set buttons to append(buttons,{"kind":"button","key":"tab-" plus text(i),"label":pages[i].title,"action":"select","payload":i,"disabled":i is state.selected})
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"row","children":buttons},{"kind":"heading","level":2,"text":pages[state.selected].title},{"kind":"text","text":pages[state.selected].content}]
'''+screen('nodes'),[event({"selected":0},"select",1,expected={"selected":1})])
app("modal",{"message":"Review this dialog."},'Return {"open":false}', '''
If event.action is "open"
    Set state.open to true
Else if event.action is "close"
    Set state.open to false
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"button","key":"open","label":"Open dialog","action":"open"},{"kind":"dialog","key":"dialog","label":"Details","action":"close","open":state.open,"children":[{"kind":"text","text":MODULE_CONFIG().message}]}]
'''+screen('nodes'),[event({"open":False},"open",expected={"open":True}),event({"open":True},"close",expected={"open":False})])
form_cfg={"fields":[{"key":"name","label":"Name"},{"key":"email","label":"Email"}]}
app("form-builder",form_cfg,'''
Let values is {}
For each field in MODULE_CONFIG().fields
    Set values[field.key] to ""
Return {"values":values,"message":"Complete the form","submitted":false}
''','''
If event.action is "submit"
    Set state.submitted to true
    For each field in MODULE_CONFIG().fields
        If trim(state.values[field.key]) is ""
            Set state.submitted to false
    Set state.message to "Please complete all fields"
    If state.submitted
        Set state.message to "Submitted locally"
Else
    Assert contains(state.values,event.key),"Unknown field"
    Set state.values[event.key] to event.value
    Set state.submitted to false
Return state
''','''
Let fields is []
For each field in MODULE_CONFIG().fields
    Set fields to append(fields,{"kind":"input","key":field.key,"label":field.label,"action":"edit","value":state.values[field.key],"required":true})
Set fields to append(fields,{"kind":"submit","key":"submit","label":"Submit"})
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"form","key":"form","label":"Form","action":"submit","children":fields},{"kind":"status","text":state.message}]
'''+screen('nodes'),[event({"values":{"name":"Mira","email":"a@example.org"},"submitted":False,"message":""},"submit",expected={"submitted":True})],["Local configured form; connect a validated server route to persist submissions."])
app("multi-step-form",{"steps":["Name","Email","Address"]},'''
Let values is []
Repeat length(MODULE_CONFIG().steps) times
    Set values to append(values,"")
Return {"step":0,"values":values,"done":false,"message":""}
''','''
Choose event.action
    When "edit"
        Set state.values[state.step] to event.value
    When "next"
        If trim(state.values[state.step]) is ""
            Set state.message to "Required field"
        Else
            Set state.message to ""
            If state.step is length(state.values) minus 1
                Set state.done to true
            Else
                Set state.step to state.step plus 1
    When "back"
        If state.step is above 0
            Set state.step to state.step minus 1
    Otherwise
        Fail "Unknown action"
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__}]
If state.done
    Set nodes to append(nodes,{"kind":"status","text":"Completed locally"})
Else
    Set nodes to append(nodes,{"kind":"input","key":"field","label":MODULE_CONFIG().steps[state.step],"action":"edit","value":state.values[state.step]})
    Set nodes to append(nodes,{"kind":"row","children":[{"kind":"button","key":"back","label":"Back","action":"back","disabled":state.step is 0},{"kind":"button","key":"next","label":"Next","action":"next"}]})
    Set nodes to append(nodes,{"kind":"status","text":state.message})
'''+screen('nodes'),[event({"step":0,"values":["Mira","",""],"done":False,"message":""},"next",expected={"step":1})])
app("dropdown",{"options":[{"label":"Blue","value":"blue"},{"label":"Green","value":"green"}]},'Return {"selected":MODULE_CONFIG().options[0].value}', '''
Assert event.action is "select","Unknown action"
For each choice in MODULE_CONFIG().options
    If choice.value is event.value
        Set state.selected to event.value
        Return state
Fail "Unknown option"
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"select","key":"select","label":"Choose","action":"select","value":state.selected,"options":MODULE_CONFIG().options},{"kind":"status","text":state.selected}]
'''+screen('nodes'),[event({"selected":"blue"},"select","green",expected={"selected":"green"})])
app("date-time-picker",{"date":"2026-12-27","time":"09:30"},'Return MODULE_CONFIG()', '''
If event.action is "date"
    Set state.date to event.value
Else if event.action is "time"
    Set state.time to event.value
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"input","key":"date","label":"Date","input_type":"date","action":"date","value":state.date},{"kind":"input","key":"time","label":"Time","input_type":"time","action":"time","value":state.time},{"kind":"status","text":state.date plus " " plus state.time}]
'''+screen('nodes'),[event({"date":"2026-12-27","time":"09:30"},"date","2026-12-28",expected={"date":"2026-12-28"})])
app("rich-text",{"initial":"Write a paragraph"},'Return {"body":MODULE_CONFIG().initial,"bold":false}', '''
If event.action is "edit"
    Assert length(event.value) is at most 8192,"Text limit"
    Set state.body to event.value
Else if event.action is "bold"
    Set state.bold to not state.bold
Return state
''','''
Let weight is 400
If state.bold
    Set weight to 800
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"input","key":"body","label":"Text","input_type":"textarea","action":"edit","value":state.body},{"kind":"button","key":"bold","label":"Toggle bold","action":"bold"},{"kind":"text","text":state.body,"style":{"font_weight":weight}}]
'''+screen('nodes'),[event({"body":"Alpha","bold":False},"bold",expected={"bold":True})],["Plain-text editor with explicit bold preview; not arbitrary HTML or document editing."])
app("theme",{"initial":"light"},'Return {"dark":MODULE_CONFIG().initial is "dark"}', '''
If event.action is "toggle"
    Set state.dark to not state.dark
Return state
''','''
Let bg is "#F0F6F5"
Let fg is "#142B38"
If state.dark
    Set bg to "#142B38"
    Set fg to "#F0F6F5"
Return {"kind":"column","children":[{"kind":"heading","text":__MODULE_TITLE__},{"kind":"button","key":"toggle","label":"Switch theme","action":"toggle"}],"style":{"background":bg,"color":fg,"padding":24,"radius":16}}
''',[event({"dark":False},"toggle",expected={"dark":True})])
app("faq-accordion",{"items":[{"question":"What is Alpha?","answer":"An AI-friendly programming language."},{"question":"Where does it run?","answer":"On the Alpha VM."}]},'Return {"open_index":-1}', '''
Assert event.value is at least 0 and event.value is below length(MODULE_CONFIG().items),"Unknown question"
If state.open_index is event.value
    Set state.open_index to -1
Else
    Set state.open_index to event.value
Return state
''','''
Let items is MODULE_CONFIG().items
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__}]
For each i in range(0,length(items))
    Set nodes to append(nodes,{"kind":"button","key":"faq-" plus text(i),"label":items[i].question,"action":"toggle","payload":i})
    If i is state.open_index
        Set nodes to append(nodes,{"kind":"text","text":items[i].answer})
'''+screen('nodes'),[event({"open_index":-1},"toggle",1,expected={"open_index":1})])
# native inline media, no remote URLs or protected recordings
swatch="iVBORw0KGgoAAAANSUhEUgAAABAAAAAQCAIAAACQkWg2AAAAFklEQVR4nGPgSYkiCTGMahjVMHw1AAAXK8oB2+83uQAAAABJRU5ErkJggg=="
photos=[{"mime":"image/png","data":swatch,"alt":"Teal sample one"},{"mime":"image/png","data":swatch,"alt":"Teal sample two"}]
for name in ["image-gallery","image-carousel","random-image-gallery"]:
    app(name,{"photos":photos},'Return {"index":0}', '''
Let count is length(MODULE_CONFIG().photos)
Assert count is above 0,"No images"
If event.action is "next"
    Set state.index to (state.index plus 1) modulo count
Else if event.action is "previous"
    Set state.index to (state.index minus 1 plus count) modulo count
Return state
''','''
Let photo is MODULE_CONFIG().photos[state.index]
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"image","mime":photo.mime,"data":photo.data,"alt":photo.alt,"style":{"width":"100%","max_width":320}},{"kind":"row","children":[{"kind":"button","key":"previous","label":"Previous","action":"previous"},{"kind":"button","key":"next","label":"Next","action":"next"}]},{"kind":"status","text":photo.alt}]
'''+screen('nodes'),[event({"index":0},"next",expected={"index":1})],["Only bounded caller-provided inline images; no remote image fetching."])
app("random-image-gallery",{"photos":photos,"seed":1},'Return {"index":0,"seed":MODULE_CONFIG().seed}', '''
Assert length(MODULE_CONFIG().photos) is above 0,"No images"
Set state.seed to (state.seed times 1103515245 plus 12345) modulo 2147483648
Set state.index to state.seed modulo length(MODULE_CONFIG().photos)
Return state
''','''
Let photo is MODULE_CONFIG().photos[state.index]
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"image","mime":photo.mime,"data":photo.data,"alt":photo.alt},{"kind":"button","key":"random","label":"Random image","action":"next"},{"kind":"status","text":photo.alt}]
'''+screen('nodes'),[event({"index":0,"seed":1},"next",expected={"index":0,"seed":1103527590})],["Seeded selection of caller-provided inline photos. No external image requests."])
# preserve existing actual native audio control with silent fictional sample
audio="UklGRnQAAABXQVZFZm10IBAAAAABAAEAQB8AAEAfAAABAAgAZGF0YVAAAACAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgICAgA=="
app("media-player",{"mime":"audio/wav","data":audio,"label":"Silent test clip"},'Return {}','Return state','''
Let media is MODULE_CONFIG()
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"audio","mime":media.mime,"data":media.data,"label":media.label}]
'''+screen('nodes'),[{"function":"APP_INIT","args":[],"expected":{}}],["Native browser playback of user-provided or fictional inline audio, no remote media."])
# page components as composable views
def view(name,config,body):
    fn="MOD_"+name.upper().replace("-","_")
    index[name]["implementation"]={"kind":"view","function":fn,"source":"Function "+fn+" with data as Map returns Any\n"+textwrap.indent(textwrap.dedent(body).strip(),"    ")+"\n","input":config,"result_type":"view","requirements":[]}
for name,title,subtitle,sections in [
("basic-website","My first website","Welcome to my site",[{"title":"About","text":"An Alpha website."},{"title":"Contact","text":"Say hello."}]),
("portfolio","My portfolio","Developer and creator",[{"title":"Project 1","text":"A calculator."},{"title":"Skills","text":"Alpha programming."}]),
("resume-page","My resume","Developer",[{"title":"Education","text":"Computer science."},{"title":"Experience","text":"Fictional internship."}]),
("landing-page","A useful product","Try it today",[{"title":"Benefit","text":"Save time."},{"title":"Details","text":"Built in Alpha."}]),
("tribute-page","A tribute","Celebrating a fictional inventor",[{"title":"Life","text":"Inspired by curiosity."},{"title":"Legacy","text":"Keep learning."}]),
("restaurant-menu","The fictional café","Today's menu",[{"title":"Soup","text":"₹120"},{"title":"Sandwich","text":"₹180"}]),
("recipe-website","Simple salad","Recipe",[{"title":"Ingredients","text":"Tomatoes, cucumber, herbs"},{"title":"Steps","text":"Wash, chop, mix."}]),
("pricing-comparison","Choose a plan","Sample prices",[{"title":"Starter","text":"Free · basic features"},{"title":"Pro","text":"₹499 · extra features"}]),
("responsive-header","My site","Navigation header",[{"title":"Home","text":"Welcome"},{"title":"About","text":"About our site"}]),
]:
    view(name,{"title":title,"subtitle":subtitle,"sections":sections},'''
Let children is [{"kind":"heading","level":1,"text":data.title,"style":{"font_size":32,"font_weight":800}},{"kind":"text","text":data.subtitle}]
Let parts is []
For each item in data.sections
    Set parts to append(parts,{"kind":"column","children":[{"kind":"heading","text":item.title},{"kind":"text","text":item.text}],"style":{"background":"#FFFFFF","color":"#142B38","padding":16,"radius":12}})
Set children to append(children,{"kind":"column","children":parts,"style":{"display":"grid","columns":2,"compact":{"columns":1},"gap":12}})
Return {"kind":"column","children":children,"style":{"padding":16,"gap":10}}
''')
view("markdown",{"text":"# Heading\nA paragraph\n- A list item"},'''
Let children is []
For each line in split(data.text,"\\n")
    If length(line) is above 0
        If length(line) is at least 2 and slice(line,0,2) is "# "
            Set children to append(children,{"kind":"heading","text":slice(line,2,length(line))})
        Else
            Set children to append(children,{"kind":"text","text":line})
Return {"kind":"column","children":children}
''')
view("accessibility",{"label":"Submit order","message":"Ready"},'''
Assert length(trim(data.label)) is above 0,"Accessible control needs a label"
Return {"kind":"column","children":[{"kind":"button","key":"accessible-button","label":data.label,"accessible_label":data.label,"action":"activate"},{"kind":"status","text":data.message}]}
''')
# actual local persistence scaffold with runtime validated state; requires --storage to persist
app("offline-sync",{"initial":"My local note"},'Return {"value":MODULE_CONFIG().initial,"revision":0}', '''
Assert event.action is "edit","Unknown action"
Assert length(event.value) is at most 8192,"Note limit"
Set state.value to event.value
Set state.revision to state.revision plus 1
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"input","key":"note","label":"Local note","input_type":"textarea","action":"edit","value":state.value},{"kind":"status","text":"Local revision: " plus text(state.revision)}]
'''+screen('nodes'),[event({"value":"old","revision":0},"edit","new",expected={"value":"new","revision":1})],["Build app with --storage for validated local persistence. Remote sync requires explicit conflict and API policies."])
index["offline-sync"]["implementation"]["source"]+='''Function APP_VALIDATE with state as Map returns Boolean
    Return typeof(get(state,"value")) is "TEXT" and typeof(get(state,"revision")) is "INTEGER" and state.revision is at least 0 and length(state.value) is at most 8192
'''
p.write_text(json.dumps(rows,ensure_ascii=False,indent=2)+"\n")
print(sum(r["implementation"] is not None for r in rows),"implemented")
