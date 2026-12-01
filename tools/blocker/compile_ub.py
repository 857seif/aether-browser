import re,json,collections
L=lambda f:open(f,encoding='utf-8',errors='ignore').read().split('\n')
net_files=['filters.txt','privacy.txt','badware.txt','easylist.txt','easyprivacy.txt']
cos_files=['filters.txt','easylist.txt']
OK={'3p','third-party','script','image','xhr','xmlhttprequest','subdocument','frame','popup','ping','media','font','stylesheet','other','important','css','1p'}
net=set();exc=set()
rn=re.compile(r'^(@@)?\|\|([a-z0-9][a-z0-9.-]*\.[a-z]{2,})\^(?:\$(.+))?$')
for f in net_files:
    for l in L(f):
        m=rn.match(l.strip())
        if not m: continue
        opts=(m.group(3) or '').split(',') if m.group(3) else []
        if any(o not in OK for o in opts) or '1p' in opts: continue
        (exc if m.group(1) else net).add(m.group(2))
net-=exc
def covered(h):
    p=h.split('.')
    return any('.'.join(p[i:]) in net for i in range(1,len(p)-1))
net=sorted(h for h in net if not covered(h))
gen=[];spec=collections.defaultdict(list)
bad=re.compile(r':has|:-abp|:xpath|:style|\+js|:matches|:upward|:remove|:contains|:not\(|:nth|:is|:where|:min-text|^\s*$|\\')
rg=re.compile(r'^([^#$ /]*)##(.+)$')
for f in cos_files:
    for l in L(f):
        l=l.strip()
        if l.startswith('!') or '#@#' in l or '#?#' in l or '#$#' in l: continue
        m=rg.match(l)
        if not m: continue
        d,s=m.groups()
        if bad.search(s) or len(s)>110: continue
        if not d:
            gen.append(s)
        else:
            ds=d.split(',')
            if any(x.startswith('~') or '*' in x for x in ds): continue
            for x in ds: spec[x].append(s)
gen=sorted(set(gen))
for k in spec: spec[k]=sorted(set(spec[k]))
print('hosts',len(net),'generic css',len(gen),'specific hosts',len(spec),'spec sels',sum(len(v) for v in spec.values()))
json.dump({'net':net,'gen':gen,'spec':spec},open('ub.json','w'))
