import json,textwrap,re
from pathlib import Path
p=Path(__file__).with_name("catalog.json")
rows=json.loads(p.read_text());index={r['name']:r for r in rows}
def body(s):return textwrap.indent(textwrap.dedent(s).strip(),"    ")
def app(name,config,init,update,view,tests,helpers="",requirements=()):
    source='Program __MODULE_TITLE__\nFunction MODULE_CONFIG returns Map\n    Return __MODULE_CONFIG__\n'+helpers+'\nFunction APP_INIT returns Map\n'+body(init)+'\nFunction APP_UPDATE with state as Map,event as Map returns Map\n'+body(update)+'\nFunction APP_VIEW with state as Map returns Map\n'+body(view)+'\n'
    index[name]['implementation']={'kind':'app','source':source,'input':config,'tests':tests,'result_type':'interactive app','requirements':list(requirements)}
def event(state,action,value=None,key="x",expected=None):return {"function":"APP_UPDATE","args":[state,{"action":action,"value":value,"key":key,"params":{},"kind":"button"}],"subset":expected}
def screen(nodes):return 'Return {"kind":"column","children":'+nodes+',"style":{"background":"__MODULE_BACKGROUND__","color":"__MODULE_FOREGROUND__","radius":16,"padding":16,"gap":10}}'
app("number-guessing",{"secret":42,"max_guess":100},'Return {"guess":"","attempts":0,"message":"Guess the number","won":false}', '''
If event.action is "edit"
    Set state.guess to event.value
Else if event.action is "reset"
    Return APP_INIT()
Else if event.action is "guess" and not state.won
    Let value is state.guess
    If length(value) is 0 or length(value) is above 6
        Set state.message to "Enter a whole number"
        Return state
    For each c in value
        If not contains("0123456789",c)
            Set state.message to "Enter a whole number"
            Return state
    Let number_guess is integer(value)
    If number_guess is below 1 or number_guess is above MODULE_CONFIG().max_guess
        Set state.message to "Outside range"
        Return state
    Set state.attempts to state.attempts plus 1
    Choose number_guess
        When MODULE_CONFIG().secret
            Set state.message to "Correct!"
            Set state.won to true
        Otherwise
            If number_guess is below MODULE_CONFIG().secret
                Set state.message to "Too low"
            Else
                Set state.message to "Too high"
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"input","key":"guess","label":"Your guess","input_type":"number","action":"edit","value":state.guess},{"kind":"button","key":"try","label":"Guess","action":"guess","disabled":state.won},{"kind":"button","key":"reset","label":"Restart","action":"reset"},{"kind":"status","text":state.message plus " · Attempts: " plus text(state.attempts)}]
'''+screen("nodes"),[event({"guess":"42","attempts":0,"message":"","won":False},"guess",expected={"won":True,"attempts":1,"message":"Correct!"})],requirements=["Deterministic configurable number, no cryptographic randomness."])
app("rock-paper-scissors",{"opponent_seed":1},'Return {"round":0,"wins":0,"losses":0,"message":"Choose rock, paper or scissors"}', '''
Let choices is ["rock","paper","scissors"]
Assert contains(choices,event.value),"Invalid choice"
Let bot is choices[(state.round plus MODULE_CONFIG().opponent_seed) modulo 3]
Set state.round to state.round plus 1
If event.value is bot
    Set state.message to "Draw against " plus bot
Else if (event.value is "rock" and bot is "scissors") or (event.value is "paper" and bot is "rock") or (event.value is "scissors" and bot is "paper")
    Set state.wins to state.wins plus 1
    Set state.message to "Win against " plus bot
Else
    Set state.losses to state.losses plus 1
    Set state.message to "Loss against " plus bot
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__}]
For each choice in ["rock","paper","scissors"]
    Set nodes to append(nodes,{"kind":"button","key":choice,"label":choice,"action":"play","payload":choice})
Set nodes to append(nodes,{"kind":"status","text":state.message plus " · Wins " plus text(state.wins)})
'''+screen("nodes"),[event({"round":0,"wins":0,"losses":0,"message":""},"play","scissors",expected={"wins":1,"round":1})])
# Reuse the previously tested genuine Alpha browser game.
raw=Path("examples/apps/tictactoe-styled.alpha").read_text()
raw=re.sub(r'^Program "[^"]+"','Program __MODULE_TITLE__',raw,count=1,flags=re.M)
raw=raw.replace('"text":"Tic-tac-toe"','"text":__MODULE_TITLE__').replace('"background":"#0F2135","color":"#EAF2FF"','"background":"__MODULE_BACKGROUND__","color":"__MODULE_FOREGROUND__"')
index["tic-tac-toe"]["implementation"]={"kind":"app","source":raw,"input":{},"tests":[{"function":"winner","args":[["X","X","X","","","","","",""]],"expected":"X"}],"result_type":"interactive app","requirements":[]}
app("word-guessing",{"word":"alpha","max_misses":6},'Return {"guessed":[],"misses":0,"won":false,"message":"Choose a letter"}', '''
Let word_value is lowercase(MODULE_CONFIG().word)
If event.action is "reset" return APP_INIT()
Assert length(event.value) is 1 and contains("abcdefghijklmnopqrstuvwxyz",event.value),"Invalid letter"
If state.won or state.misses is at least MODULE_CONFIG().max_misses or contains(state.guessed,event.value) return state
Set state.guessed to append(state.guessed,event.value)
If not contains(word_value,event.value)
    Set state.misses to state.misses plus 1
Set state.won to true
For each c in word_value
    If not contains(state.guessed,c)
        Set state.won to false
Set state.message to "Keep guessing"
If state.won
    Set state.message to "You won!"
Else if state.misses is at least MODULE_CONFIG().max_misses
    Set state.message to "Word was " plus word_value
Return state
''','''
Let revealed is ""
For each c in lowercase(MODULE_CONFIG().word)
    If contains(state.guessed,c)
        Set revealed to revealed plus c plus " "
    Else
        Set revealed to revealed plus "_ "
Let buttons is []
For each c in "abcdefghijklmnopqrstuvwxyz"
    Set buttons to append(buttons,{"kind":"button","key":"letter-" plus c,"label":c,"action":"guess","payload":c,"disabled":contains(state.guessed,c) or state.won or state.misses is at least MODULE_CONFIG().max_misses})
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"heading","text":revealed},{"kind":"row","children":buttons},{"kind":"status","text":state.message},{"kind":"button","key":"reset","label":"Restart","action":"reset"}]
'''+screen("nodes"),[event({"guessed":[],"misses":0,"won":False,"message":""},"guess","z",expected={"misses":1,"guessed":["z"]})])
app("memory-cards",{"cards":["A","B","A","B","C","C"]},'Return {"open_cards":[],"matched":[],"moves":0}', '''
If event.action is "reset" return APP_INIT()
Assert event.value is at least 0 and event.value is below length(MODULE_CONFIG().cards),"Invalid card"
If contains(state.matched,event.value) return state
If length(state.open_cards) is 2
    Set state.open_cards to []
If contains(state.open_cards,event.value) return state
Set state.open_cards to append(state.open_cards,event.value)
If length(state.open_cards) is 2
    Set state.moves to state.moves plus 1
    Let first is state.open_cards[0]
    Let second is state.open_cards[1]
    If MODULE_CONFIG().cards[first] is MODULE_CONFIG().cards[second]
        Set state.matched to append(append(state.matched,first),second)
        Set state.open_cards to []
Return state
''','''
Let buttons is []
For each i in range(0,length(MODULE_CONFIG().cards))
    Let label is "?"
    If contains(state.matched,i) or contains(state.open_cards,i)
        Set label to MODULE_CONFIG().cards[i]
    Set buttons to append(buttons,{"kind":"button","key":"card-" plus text(i),"label":label,"action":"flip","payload":i,"disabled":contains(state.matched,i)})
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"column","children":buttons,"style":{"display":"grid","columns":3}},{"kind":"status","text":"Moves " plus text(state.moves) plus " · Matched " plus text(length(state.matched))},{"kind":"button","key":"reset","label":"Restart","action":"reset"}]
'''+screen("nodes"),[event({"open_cards":[0],"matched":[],"moves":0},"flip",2,expected={"matched":[0,2],"moves":1})])
app("dice-game",{"seed":7},'Return {"seed":MODULE_CONFIG().seed,"die1":1,"die2":1,"rolls":0}', '''
Set state.seed to (state.seed times 1103515245 plus 12345) modulo 2147483648
Set state.die1 to state.seed modulo 6 plus 1
Set state.seed to (state.seed times 1103515245 plus 12345) modulo 2147483648
Set state.die2 to state.seed modulo 6 plus 1
Set state.rolls to state.rolls plus 1
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"heading","text":text(state.die1) plus " + " plus text(state.die2)},{"kind":"button","key":"roll","label":"Roll dice","action":"roll"},{"kind":"status","text":"Total " plus text(state.die1 plus state.die2)}]
'''+screen("nodes"),[event({"seed":7,"die1":1,"die2":1,"rolls":0},"roll",expected={"rolls":1})],requirements=["Seeded simulation only, not for gambling or cryptographic randomness."])
# live timer tasks
for name,seconds,mode in [("pomodoro",1500,"down"),("stopwatch",0,"up"),("countdown",60,"down")]:
    tick='Set state.seconds to state.seconds plus 1' if mode=="up" else '''If state.seconds is above 0
                Set state.seconds to state.seconds minus 1
            If state.seconds is 0
                Set state.running to false'''
    app(name,{"seconds":seconds},'Return {"seconds":MODULE_CONFIG().seconds,"running":false}', '''
Choose event.action
    When "start"
        Set state.running to true
    When "pause"
        Set state.running to false
    When "reset"
        Return APP_INIT()
    When "tick"
        If state.running
            '''+tick+'''
    Otherwise
        Fail "Unknown timer event"
Return state
''','''
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"heading","text":text(quotient(state.seconds,60)) plus " min " plus text(state.seconds modulo 60) plus " sec"},{"kind":"row","children":[{"kind":"button","key":"start","label":"Start","action":"start","disabled":state.running},{"kind":"button","key":"pause","label":"Pause","action":"pause","disabled":not state.running},{"kind":"button","key":"reset","label":"Reset","action":"reset"}]}]
If state.running
    Set nodes to append(nodes,{"kind":"timer","key":"clock","action":"tick","interval_ms":1000,"repeat":true})
'''+screen("nodes"),[event({"seconds":10,"running":True},"tick",expected={"seconds":11 if mode=="up" else 9})],requirements=["Browser scheduling timer, not precision background timing."])
app("snake",{"size":6},'Return {"snake":[[2,2],[1,2]],"dx":1,"dy":0,"food":[4,2],"score":0,"running":true,"lost":false}', '''
If event.action is "reset" return APP_INIT()
If event.action is "direction"
    Let motion is event.value
    If motion[0] is not -state.dx or motion[1] is not -state.dy
        Set state.dx to motion[0]
        Set state.dy to motion[1]
    Return state
If event.action is "pause"
    Set state.running to not state.running
    Return state
If not state.running or state.lost return state
Let head is [state.snake[0][0] plus state.dx,state.snake[0][1] plus state.dy]
Let size is MODULE_CONFIG().size
If head[0] is below 0 or head[1] is below 0 or head[0] is at least size or head[1] is at least size
    Set state.lost to true
    Set state.running to false
    Return state
Let grow is head is state.food
Let retained is state.snake
If not grow
    Set retained to slice(retained,0,length(retained) minus 1)
If contains(retained,head)
    Set state.lost to true
    Set state.running to false
    Return state
Let next_snake is [head]
For each cell in retained
    Set next_snake to append(next_snake,cell)
Set state.snake to next_snake
If grow
    Set state.score to state.score plus 1
    For each y in range(0,size)
        For each x in range(0,size)
            If not contains(state.snake,[x,y])
                Set state.food to [x,y]
                Return state
    Set state.running to false
Return state
''','''
Let cells is []
Let size is MODULE_CONFIG().size
For each y in range(0,size)
    For each x in range(0,size)
        Let mark is "·"
        If contains(state.snake,[x,y])
            Set mark to "■"
        Else if state.food is [x,y]
            Set mark to "●"
        Set cells to append(cells,{"kind":"text","text":mark,"style":{"text_align":"center","padding":4}})
Let board is {"kind":"column","children":cells,"style":{"display":"grid","columns":size,"gap":1}}
Let buttons is []
For each direction in [{"name":"Up","vector":[0,-1]},{"name":"Down","vector":[0,1]},{"name":"Left","vector":[-1,0]},{"name":"Right","vector":[1,0]}]
    Set buttons to append(buttons,{"kind":"button","key":direction.name,"label":direction.name,"action":"direction","payload":direction.vector})
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},board,{"kind":"row","children":buttons},{"kind":"button","key":"pause","label":"Pause / resume","action":"pause"},{"kind":"button","key":"reset","label":"Restart","action":"reset"},{"kind":"status","text":"Score: " plus text(state.score)}]
If state.running and not state.lost
    Set nodes to append(nodes,{"kind":"timer","key":"motion","action":"tick","interval_ms":500,"repeat":true})
'''+screen("nodes"),[event({"snake":[[2,2],[1,2]],"dx":1,"dy":0,"food":[4,2],"score":0,"running":True,"lost":False},"tick",expected={"snake":[[3,2],[2,2]]})])
app("pong",{"width":240,"height":160},'Return {"x":120,"y":80,"dx":4,"dy":3,"paddle":100,"score":0,"running":true}', '''
If event.action is "reset" return APP_INIT()
If event.action is "left"
    Set state.paddle to state.paddle minus 12
    If state.paddle is below 0
        Set state.paddle to 0
    Return state
If event.action is "right"
    Set state.paddle to state.paddle plus 12
    If state.paddle is above MODULE_CONFIG().width minus 40
        Set state.paddle to MODULE_CONFIG().width minus 40
    Return state
If event.action is "pause"
    Set state.running to not state.running
    Return state
If not state.running return state
Set state.x to state.x plus state.dx
Set state.y to state.y plus state.dy
If state.x is below 5 or state.x is above MODULE_CONFIG().width minus 5
    Set state.dx to 0 minus state.dx
    Set state.x to state.x plus state.dx
If state.y is below 5
    Set state.dy to 0 minus state.dy
    Set state.y to 5
If state.y is above MODULE_CONFIG().height minus 15
    If state.x is at least state.paddle and state.x is at most state.paddle plus 40
        Set state.dy to 0 minus state.dy
        Set state.y to MODULE_CONFIG().height minus 15
        Set state.score to state.score plus 1
    Else
        Set state.running to false
Return state
''','''
Let canvas is {"kind":"canvas","key":"pong-board","action":"canvas","label":"Pong board","width":MODULE_CONFIG().width,"height":MODULE_CONFIG().height,"commands":[{"kind":"circle","x":state.x,"y":state.y,"r":5,"color":"#0C5349"},{"kind":"rect","x":state.paddle,"y":MODULE_CONFIG().height minus 10,"w":40,"h":8,"color":"#263D4B"}]}
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},canvas,{"kind":"row","children":[{"kind":"button","key":"left","label":"Left","action":"left"},{"kind":"button","key":"right","label":"Right","action":"right"},{"kind":"button","key":"pause","label":"Pause","action":"pause"},{"kind":"button","key":"reset","label":"Restart","action":"reset"}]},{"kind":"status","text":"Score: " plus text(state.score)}]
If state.running
    Set nodes to append(nodes,{"kind":"timer","key":"pong-timer","action":"tick","interval_ms":100,"repeat":true})
'''+screen("nodes"),[event({"x":120,"y":80,"dx":4,"dy":3,"paddle":100,"score":0,"running":True},"tick",expected={"x":124,"y":83})])
app("whack-a-mole",{"cells":9,"rounds":20},'Return {"target":0,"score":0,"round":0,"running":true}', '''
If event.action is "reset" return APP_INIT()
If not state.running return state
If event.action is "hit"
    If event.value is state.target
        Set state.score to state.score plus 1
        Set state.target to (state.target plus 2) modulo MODULE_CONFIG().cells
Else
    Set state.round to state.round plus 1
    Set state.target to (state.target plus 5) modulo MODULE_CONFIG().cells
If state.round is at least MODULE_CONFIG().rounds
    Set state.running to false
Return state
''','''
Let cells is []
For each i in range(0,MODULE_CONFIG().cells)
    Let label is "·"
    If state.target is i and state.running
        Set label to "Mole"
    Set cells to append(cells,{"kind":"button","key":"hole-" plus text(i),"label":label,"action":"hit","payload":i,"disabled":not state.running})
Let nodes is [{"kind":"heading","text":__MODULE_TITLE__},{"kind":"column","children":cells,"style":{"display":"grid","columns":3}},{"kind":"status","text":"Score: " plus text(state.score)},{"kind":"button","key":"reset","label":"Restart","action":"reset"}]
If state.running
    Set nodes to append(nodes,{"kind":"timer","key":"mole-time","action":"tick","interval_ms":800,"repeat":true})
'''+screen("nodes"),[event({"target":0,"score":0,"round":0,"running":True},"hit",0,expected={"score":1})])
# actual 9x9 solver. Pre-filled cells validated by temporarily clearing each one.
index["sudoku-solver"]["implementation"]={
"kind":"logic","function":"MOD_SUDOKU_SOLVER","input":{"grid":[[0,3,4,6,7,8,9,1,2],[6,7,2,1,9,5,3,4,8],[1,9,8,3,4,2,5,6,7],[8,5,9,7,6,1,4,2,3],[4,2,6,8,5,3,7,9,1],[7,1,3,9,2,4,8,5,6],[9,6,1,5,3,7,2,8,4],[2,8,7,4,1,9,6,3,5],[3,4,5,2,8,6,1,7,9]]},
"expected":[[5,3,4,6,7,8,9,1,2],[6,7,2,1,9,5,3,4,8],[1,9,8,3,4,2,5,6,7],[8,5,9,7,6,1,4,2,3],[4,2,6,8,5,3,7,9,1],[7,1,3,9,2,4,8,5,6],[9,6,1,5,3,7,2,8,4],[2,8,7,4,1,9,6,3,5],[3,4,5,2,8,6,1,7,9]],
"result_type":"grid","requirements":["Bounded search; very hard puzzles can exhaust VM step limits."],
"source":'''Function MOD_SUDOKU_LEGAL with board as List,row as Integer,col as Integer,digit as Integer returns Boolean
    Let box_row is quotient(row,3) times 3
    Let box_col is quotient(col,3) times 3
    For each i in range(0,9)
        If board[row][i] is digit or board[i][col] is digit return false
    For each y in range(box_row,box_row plus 3)
        For each x in range(box_col,box_col plus 3)
            If board[y][x] is digit return false
    Return true
Function MOD_SUDOKU_SEARCH with board as List returns Any
    For each row in range(0,9)
        For each col in range(0,9)
            If board[row][col] is 0
                For each digit in range(1,10)
                    If MOD_SUDOKU_LEGAL(board,row,col,digit)
                        Let candidate is board
                        Set candidate[row][col] to digit
                        Let answer is MOD_SUDOKU_SEARCH(candidate)
                        If answer is not nothing return answer
                Return nothing
    Return board
Function MOD_SUDOKU_SOLVER with data as Map returns Any
    Let board is data.grid
    Assert length(board) is 9,"Expected nine rows"
    For each row in range(0,9)
        Assert length(board[row]) is 9,"Expected nine columns"
        For each col in range(0,9)
            Let digit is board[row][col]
            Assert typeof(digit) is "INTEGER" and digit is at least 0 and digit is at most 9,"Invalid digit"
            If digit is not 0
                Let copy is board
                Set copy[row][col] to 0
                Assert MOD_SUDOKU_LEGAL(copy,row,col,digit),"Invalid given digit"
    Return MOD_SUDOKU_SEARCH(board)
'''}
p.write_text(json.dumps(rows,ensure_ascii=False,indent=2)+"\n")
print(sum(r["implementation"] is not None for r in rows),"implemented")
