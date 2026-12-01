import os
import re,json,subprocess,collections
L=lambda f:open(f,encoding='utf-8',errors='ignore').read().split('\n')
OKALL={'3p','third-party','script','image','xhr','xmlhttprequest','subdocument','frame','ping','media','font','stylesheet','other','important','css'}
TP={'3p','third-party','script','image','xhr','xmlhttprequest','ping'}
rn=re.compile(r'^(@@)?\|\|([a-z0-9][a-z0-9.-]*\.[a-z]{2,})\^(?:\$(.+))?$')
net=set();exc=set()
for f in ['filters.txt','privacy.txt','badware.txt','easylist.txt','easyprivacy.txt']:
    core=f in('filters.txt','privacy.txt','badware.txt')
    for l in L(f):
        m=rn.match(l.strip())
        if not m: continue
        opts=m.group(3).split(',') if m.group(3) else []
        if any(o not in OKALL for o in opts): continue
        if m.group(1): exc.add(m.group(2));continue
        if core or (set(opts)&TP): net.add(m.group(2))
net-=exc
net=sorted(h for h in net if not any('.'.join(h.split('.')[i:]) in net for i in range(1,len(h.split('.'))-1)))
d=json.load(open('ub.json'))
gen=[s for s in d['gen'] if re.match(r'^[.#][\w-]+$',s)]
spec=d['spec']
allsel=sorted(set(gen)|{s for v in spec.values() for s in v})
open('val.html','w').write('<script>var S='+json.dumps(allsel).replace('</','<\\/')+';var ok=[];for(var i=0;i<S.length;i++){try{document.createDocumentFragment().querySelector(S[i]);ok.push(i)}catch(e){}};document.title="x";document.write("<pre id=r>"+ok.join(",")+"</pre>")</script>')
out=subprocess.run(['timeout','60',os.environ['BROWSER_BIN'],'--headless=new','--no-sandbox','--disable-gpu','--dump-dom','file://'+os.path.abspath('val.html')+''],capture_output=True,text=True).stdout
ok=set(int(x) for x in re.search(r'<pre id="r">([^<]*)</pre>',out).group(1).split(',') if x)
good={allsel[i] for i in ok}
print('valid',len(good),'of',len(allsel))
gen=[s for s in gen if s in good]
specl=[]
for h,v in sorted(spec.items()):
    v=[s for s in v if s in good]
    if v: specl.append(h+'\t'+'\x1f'.join(v))
data={'H':','.join(net),'G':'\n'.join(gen),'S':'\n'.join(specl)}
rt=open('ub_runtime.js',encoding='utf-8').read()
js=rt.replace('/*@@DATA@@*/','var UB='+json.dumps(data,ensure_ascii=True).replace('"#','"\\u0023')+';')
assert '"#' not in js
open('ublock.js','w',encoding='utf-8').write(js)
print('hosts',len(net),'gen',len(gen),'spec hosts',len(specl),'bytes',len(js))
