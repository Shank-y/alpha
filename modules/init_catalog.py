"""Maintainer tool: construct the stable 168-entry map from two 100-item lists."""
import json
from pathlib import Path
root=Path(__file__).resolve().parent
groups=['layout','interaction','identity','backend','commerce','business','reporting','content','utilities','reliability']
learn=['fundamentals','calculations','text','data','websites','interface','games','productivity','api-projects','fullstack']
def read(file):return [line.split('\t') for line in (root/file).read_text().splitlines()]
out={}
for rank,key,title in read('roadmap.tsv'):
    out[key]={'id':'MODULE.'+key.upper().replace('-','_'),'name':key,'title':title,'group':groups[(int(rank)-1)//10],'original':[f'common:{rank}'],'aliases':[],'implementation':None}
for row in read('beginner.tsv'):
    rank,key,title,*overlap=row
    if overlap:
        out[overlap[0]]['original'].append(f'beginner:{rank}')
        out[overlap[0]]['aliases'].append(key)
    else:
        out[key]={'id':'MODULE.'+key.upper().replace('-','_'),'name':key,'title':title,'group':learn[(int(rank)-1)//10],'original':[f'beginner:{rank}'],'aliases':[],'implementation':None}
assert len(out)==168 and sum(len(x['original']) for x in out.values())==200
p=root/'catalog.json'
previous={e['name']:e for e in json.loads(p.read_text())} if p.exists() else {}
for key,row in out.items():
    if key in previous:
        for field in ('implementation','presets','variants'):
            if field in previous[key]:row[field]=previous[key][field]
p.write_text(json.dumps(list(out.values()),ensure_ascii=False,indent=2)+'\n')
