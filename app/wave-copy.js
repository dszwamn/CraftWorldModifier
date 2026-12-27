// One in-memory draft across the component files and data/wave.xml. Only a
// checked document can be staged. The shared XML editor handles all output.
(() => {
  'use strict';
  const labels={
    interval_days:'波次间隔（天）',start_level:'起始等级',start_population:'起始数量',
    spawns_max_count:'每波怪物上限',spawn_interval:'出怪间隔',difficult_ratio:'难度系数',
    portals_per_anchor:'每处传送门数',portal_min_distance:'最小门距',portal_max_distance:'最大门距',
    dwarf_home_weight:'主仓库权重',dwarf_post_weight:'哨所权重',defend_portal_weight:'守门权重',
    population:'种群权重',population_transport:'运输种群权重',weight:'默认权重',count:'数量',level:'等级'
  };
  const key=p=>JSON.stringify([p.file,p.index]);
  const hash=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
  const positive=(s,int)=>typeof s==='string'&&(int?/^\d{1,10}$/:/^\d{1,10}(?:\.\d{1,6})?$/).test(s)&&+s>0&&+s<=4294967295;
  const fields=['file','file_revision','index','id','field','before'];
  const matches=(a,b)=>fields.every(f=>a?.[f]===b?.[f]);
  const same=(a,b)=>a.size===b.size&&[...a].every(([k,v])=>b.get(k)===v);
  const defaults='data/wave.xml';
  const change=(p,after)=>Object.fromEntries([...fields.map(k=>[k,p[k]]),['after',after]]);
  function catalog(data){
    const files=new Map(data.components.map(c=>[c.file,{name:c.name,hash:c.sha256}]));
    if(data.ratios.length)files.set(defaults,{name:'默认敌人',hash:data.ratios_sha256});
    const points=new Map(),indexes=new Map();
    for(const p of data.editable){
      if(!p||files.get(p.file)?.hash!==p.file_revision||!hash(p.file_revision)||
         !Object.hasOwn(labels,p.field)||typeof p.integer!=='boolean'||!positive(p.before,p.integer)||
         typeof p.id!=='string'||!p.id||p.index!==(indexes.get(p.file)||0))
        throw Error('波次文件、序号或当前值不一致。');
      indexes.set(p.file,p.index+1);points.set(key(p),p);
    }
    if(!points.size)throw Error('当前来源没有已核对的数值字段。');
    return {points,files:[...files].filter(([file])=>indexes.has(file))};
  }
  function read(doc,points){
    const p=doc?.project,values=new Map(),totals=new Map();
    const fail=()=>{throw Error('波次清单与本地来源、字段或数值不一致。');};
    if(!hash(doc?.revision)||p?.format!=='ctw-wave-copy/1'||!Number.isInteger(p.fields)||p.fields<1||
       p.fields>4096||!Array.isArray(p.files)||!p.files.length||!Array.isArray(p.changes)||p.fields!==p.changes.length)fail();
    for(const c of p.changes){
      const k=key(c),point=points.get(k);
      if(!point||values.has(k)||!matches(c,point)||!positive(c.after,point.integer)||+c.after===+point.before)fail();
      values.set(k,c.after);
      totals.set(c.file,{hash:c.file_revision,n:(totals.get(c.file)?.n||0)+1});
    }
    for(const f of p.files){
      const group=totals.get(f.file);
      if(!group||f.original!==group.hash||!hash(f.copy)||f.original===f.copy||f.fields!==group.n||
          !Number.isSafeInteger(f.bytes)||f.bytes<1||f.bytes>2097152)fail();
      totals.delete(f.file);
    }
    if(totals.size)fail();
    return values;
  }
  const panel=`<section id="wave-copy">
    <div class="wc-line"><select id="wc-source" aria-label="波次来源"></select>
      <input id="wc-search" type="search" placeholder="搜索参数或怪物" aria-label="搜索波次参数">
      <button class="btn" id="wc-draft" aria-pressed="false">只看草稿</button>
      <button class="btn" id="wc-back">返回资料</button>
    </div>
    <div class="wc-table"><table class="v2-table"><thead><tr><th>来源</th><th>参数</th><th>原值</th><th>目标值</th><th></th></tr></thead>
      <tbody></tbody></table></div>
    <div id="wc-status" role="status"></div>
    <div class="wc-line"><strong id="wc-total">草稿 0 项</strong><button class="btn" id="wc-undo">撤销</button>
      <button class="btn" id="wc-redo">重做</button><button class="btn" id="wc-clear">清空</button>
      <button class="btn" id="wc-load" hidden>载入暂存</button>
      <button class="btn soft" id="wc-review">核对差异</button><button class="btn primary" id="wc-stage">暂存到整合</button>
    </div></section>`;

  function create({dialog,escape,invoke,xmlBundle,source,validWaveCatalog}){
    let state=null;
    async function open(initial={}){
      dialog('红门波次副本',panel);
      const host=document.getElementById('wave-copy'),el=k=>host.querySelector('#wc-'+k);
      const tbody=host.querySelector('tbody'),origin=source(),here=()=>host.isConnected&&origin===source();
      const message=(s,warn=false)=>{el('status').textContent=s;el('status').classList.toggle('gold',warn);};
      const back=el('back');
      if(initial.document)back.textContent='返回整合';
      back.onclick=initial.back||xmlBundle.open;
      let data,points,files,verified=null,draft=false,dirty=false;
      const lock=flag=>{host.inert=flag;host.setAttribute('aria-busy',String(flag));};
      lock(true);message('正在读取波次文件…');
      try{
        data=await invoke('get_wave_catalog');
        if(!here())throw Error('本地来源已变化，请重新打开。');
        if(!validWaveCatalog(data))throw Error(data?.error||'波次资料不完整。');
        ({points,files}=catalog(data));
      }catch(e){
        if(host.isConnected){
          for(const node of host.querySelectorAll('button,input,select'))node.disabled=node!==back;
          message(e?.message||String(e),true);lock(false);
        }
        return;
      }
      // Navigating to the local data page can refresh the UI generation
      // without changing any files. Retain uncommitted edits only for the
      // same canonical installation and the same complete catalog.
      const stale=state&&(state.root!==data.game_root||state.sha!==data.source_sha256);
      if(!state||stale)state={sha:data.source_sha256,root:data.game_root,values:new Map(),undo:[],redo:[]};
      const session=state,entries=[...points.values()],sources=new Map(files);
      const refresh=xmlBundle.link(el('stage'),()=>here()?verified:null,message);
      const sourceBox=el('source');
      sourceBox.add(new Option('全部来源',''));
      for(const [name,f] of files)sourceBox.add(new Option(window.CTWDirectorGuide.name(f.name),name));
      sourceBox.value=files.find(([,f])=>f.name===initial.component)?.[0]||'';
      const notice=()=>message('只调整所选 XML 副本。整数或正小数，最多 6 位小数。原件、本局倒计时和已生成的门保持不变。');
      function controls(){
        el('total').textContent='草稿 '+session.values.size+' 项';
        el('draft').setAttribute('aria-pressed',String(draft));
        el('draft').textContent=draft?'全部参数':'只看草稿';
        sourceBox.options[0].textContent=draft?'草稿中的全部来源':'全部来源';
        el('undo').disabled=!session.undo.length;
        el('redo').disabled=!session.redo.length;
        el('review').disabled=el('clear').disabled=!session.values.size;
        refresh(false);
      }
      function render(){
        const q=el('search').value.trim().toLowerCase();
        tbody.innerHTML=entries.map((p,i)=>{
          const k=key(p),v=session.values.get(k),name=sources.get(p.file).name;
          if(draft?!v:sourceBox.value&&sourceBox.value!==p.file)return '';
          const title=labels[p.field],hint=p.id===name?p.field:window.CTWDirectorGuide.name(p.id);
          if(q&&![name,window.CTWDirectorGuide.label(name),title,hint,p.field].some(s=>s.toLowerCase().includes(q)))return '';
          return `<tr data-wc="${i}" data-parameter="${escape(p.field)}" ${v?'data-edited':''}>
           <td title="${escape(p.file)}">${escape(window.CTWDirectorGuide.label(name))}</td>
           <td>${escape(title)}<small>${escape(hint)}</small></td>
           <td>${escape(p.before)}</td>
           <td><input aria-label="${escape(name+' '+title+' '+hint)}" inputmode="${p.integer?'numeric':'decimal'}"
            maxlength="17" placeholder="${p.integer?'正整数':'正数'}" value="${escape(v||'')}"></td>
           <td><button class="btn" ${v?'':'disabled'}>恢复</button></td></tr>`;
        }).join('')||'<tr><td colspan="5">没有符合条件的参数。</td></tr>';
        controls();
      }
      function update(next,record=true){
        if(record){session.undo=[...session.undo.slice(-19),session.values];session.redo=[];}
        session.values=next;verified=null;dirty=false;
        if(!next.size)draft=false;
        notice();render();
      }
      function showDraft(){
        draft=true;el('search').value='';sourceBox.value='';render();
      }
      el('search').oninput=render;
      sourceBox.onchange=()=>{draft=false;render();};
      el('draft').onclick=()=>{if(draft){draft=false;render();}else showDraft();};
      el('undo').onclick=()=>{session.redo.push(session.values);update(session.undo.pop(),false);};
      el('redo').onclick=()=>{session.undo.push(session.values);update(session.redo.pop(),false);};
      el('clear').onclick=()=>update(new Map());
      tbody.oninput=e=>{
        if(!e.target.matches('input'))return;
        const tr=e.target.closest('tr'),p=entries[Number(tr.dataset.wc)],k=key(p);
        if(!dirty){session.undo=[...session.undo.slice(-19),session.values];session.redo=[];}
        dirty=true;verified=null;
        const next=new Map(session.values),value=e.target.value;
        if(value===''||positive(value,p.integer)&&+value===+p.before)next.delete(k);
        else next.set(k,value);
        session.values=next;
        tr.toggleAttribute('data-edited',next.has(k));tr.querySelector('button').disabled=!next.has(k);
        const invalid=value!==''&&!positive(value,p.integer);
        e.target.setAttribute('aria-invalid',String(invalid));
        if(invalid)message(p.integer?'该参数需要正整数。':'请填正数，最多 6 位小数。',true);else notice();
        controls();
      };
      tbody.addEventListener('focusout',()=>{dirty=false;});
      tbody.onclick=e=>{
        const b=e.target.closest('button');
        if(!b||b.disabled)return;
        const next=new Map(session.values);
        next.delete(key(entries[Number(b.closest('tr').dataset.wc)]));update(next);
      };
      async function review(pending){
        if(!here())return message('来源已切换，请重新打开。',true);
        verified=null;refresh(true);
        const previous=session.values,requested=pending||previous,changes=[];
        for(const [k,v] of requested){
          const p=points.get(k);
          if(!positive(v,p.integer)){
            draft=false;el('search').value='';sourceBox.value=p.file;render();
            const input=tbody.querySelector('[data-wc="'+entries.indexOf(p)+'"] input');
            input?.focus();input?.setAttribute('aria-invalid','true');
            return message(labels[p.field]+(p.integer?'需要正整数。':'需要正数，最多 6 位小数。'),true);
          }
          changes.push(change(p,v));
        }
        lock(true);message('正在按原值生成副本并核对还原…');
        try{
          const r=await invoke('preview_wave_copy',{changes});
          if(!here()||session.values!==previous)throw Error('来源或草稿已变化，请重新打开。');
          if(!r?.ok)throw Error(r?.error||'入侵规则副本校验失败。');
          if(r.read_only!==true||r.applied!==false||r.verified_rollback!==true||
              !same(requested,read(r.document,points))||pending&&r.document.revision!==initial.document.revision)
            throw Error('返回的波次副本与草稿不一致。');
          if(pending){if(!same(previous,pending))update(pending);el('load').hidden=true;}
          verified=r.document;showDraft();
          message('已核对 '+changes.length+' 项 · '+verified.project.files.length+' 份 XML。可暂存到整合，再导出独立副本。');
        }catch(e){if(host.isConnected)message(e?.message||String(e),true);}
        finally{if(host.isConnected){lock(false);controls();}}
      }
      el('review').onclick=()=>review();
      lock(false);render();notice();
      if(stale)message('来源已变化，原草稿已失效，请重新选择。',true);
      if(initial.document){
        try{
          const pending=read(initial.document,points);
          if(!session.values.size||same(pending,session.values))await review(pending);
          else{
            showDraft();el('load').hidden=false;el('load').onclick=()=>review(pending);
            message('草稿与暂存不同。点击“载入暂存”可替换草稿，之后可撤销。',true);
          }
        }catch(e){message((e?.message||String(e))+' 可返回整合另存原件。',true);}
      }
    }
    return {open};
  }
  window.CTWWaveCopy=Object.assign(create,{labels});
})();
