// Independent copies of spell definitions from local items XML. A live spell
// ID alone cannot identify the source file or the item that provided a value.
(() => {
  'use strict';
  const key=r=>JSON.stringify([r.file,r.index]);
  const fieldKey=(r,name=r.field)=>JSON.stringify([r.file,r.index,name]);
  const hash=v=>typeof v==='string'&&/^[0-9a-f]{64}$/.test(v);
  const id=v=>typeof v==='string'&&/^[a-zA-Z0-9_.-]+$/.test(v);
  const natural=v=>Number.isSafeInteger(v)&&v>=0;
  function parsed(s,kind){
    if(typeof s!=='string'||s.length>32)return null;
    if(kind==='int')return /^-?\d+$/.test(s)&&Number(s)>=0&&Number(s)<=2147483647?Number(s):null;
    return kind==='float'&&/^-?\d+(?:\.\d+)?$/.test(s)&&Number.isFinite(Math.fround(Number(s)))?Math.fround(Number(s)):null;
  }
  function catalogFrom(data){
    const fail=()=>{throw Error('法术目录不完整，请重新打开。');};
    if(data?.ok!==true||data.read_only!==true||!Array.isArray(data.rows)||!data.rows.length||
       data.rows.length!==data.entries||!natural(data.files)||data.fields>20000)fail();
    const byKey=new Map(),files=new Map(),spells=new Map();
    let fields=0,editable=0;
    for(const row of data.rows){
      if(!row||!id(row.item)||!id(row.spell)||!natural(row.index)||typeof row.title!=='string'||!row.title||
         typeof row.file!=='string'||!row.file||!hash(row.file_revision)||byKey.has(key(row))||
         files.has(row.file)&&files.get(row.file)!==row.file_revision||!Array.isArray(row.fields)||!row.fields.length)fail();
      const seen=new Set();
      for(const f of row.fields){
        if(!f||!id(f.name)||seen.has(f.name)||!['int','float'].includes(f.kind)||!Number.isFinite(f.default)||
           typeof f.label!=='string'||!f.label||!(f.value===null||typeof f.value==='string')||
           (f.reason===null?parsed(f.value,f.kind)===null:typeof f.reason!=='string'||!f.reason))fail();
        seen.add(f.name);fields++;
        if(!f.reason)editable++;
      }
      byKey.set(key(row),row);files.set(row.file,row.file_revision);
      spells.set(row.spell,(spells.get(row.spell)||0)+1);
    }
    if(fields!==data.fields||spells.size!==data.spells||files.size>data.files)fail();
    return {byKey,files,spells,rows:data.rows,editable,fields};
  }
  function valid(change,catalog){
    const row=change&&catalog.byKey.get(key(change));
    if(!row||row.item!==change.item||row.spell!==change.spell||row.file_revision!==change.file_revision)return false;
    const f=row.fields.find(f=>f.name===change.field);
    return !!f&&!f.reason&&f.value===change.before&&parsed(change.after,f.kind)!==null&&
      parsed(change.after,f.kind)!==parsed(change.before,f.kind);
  }
  const summaryMatches=(r,p)=>r?.ok===true&&r.read_only===true&&r.verified_rollback===true&&
    hash(r.revision)&&['revision','entries','fields','files','bytes'].every(k=>r[k]===p[k]);
  function checkPreview(r,catalog,wanted){
    const project=r?.document?.project;
    if(!project||project.format!=='ctw-magic-copy/1'||!Array.isArray(project.changes)||!project.changes.length||
      project.changes.length>4096||!Array.isArray(project.files)||wanted&&wanted.size!==project.changes.length)return false;
    const seen=new Set(),rows=new Set(),files=new Map();
    for(const c of project.changes){
      if(!valid(c,catalog)||seen.has(fieldKey(c))||wanted&&wanted.get(fieldKey(c))?.after!==c.after)return false;
      seen.add(fieldKey(c));rows.add(key(c));files.set(c.file,(files.get(c.file)||0)+1);
    }
    let bytes=0;
    for(const f of project.files){
      if(!f||!files.has(f.file)||files.get(f.file)!==f.fields||catalog.files.get(f.file)!==f.original||
        !hash(f.copy)||f.copy===f.original||!natural(f.bytes)||!f.bytes)return false;
      bytes+=f.bytes;files.delete(f.file);
    }
    return !files.size&&summaryMatches(r,{revision:r.document.revision,entries:rows.size,
      fields:seen.size,files:project.files.length,bytes});
  }
  const panel=[
    '<section id="magic-copy"><div class="mx-bar"><input id="mx-search" type="search" placeholder="搜索法术、物品或参数" aria-label="搜索法术、物品或参数">',
    '<select id="mx-file" aria-label="来源文件"><option value="">全部来源</option></select>',
    '<select id="mx-filter" aria-label="筛选法术"><option value="">全部物品</option><option value="draft">已加入清单</option>',
    '<option value="multiple">同一法术有多项</option><option value="protected">含保留参数</option></select>',
    '<button class="btn" id="mx-import">导入清单…</button><input type="file" accept=".json,application/json" id="mx-upload" hidden></div>',
    '<div class="mx-main"><section class="mx-left"><div class="mx-bar mx-header"><b>法术与物品</b><span id="mx-matches"></span></div><div id="mx-list"></div></section>',
    '<section class="mx-side"><div id="mx-empty"><h3>选择一个法术物品</h3><p id="mx-summary"></p>',
    '<p>同一法术可能有多个物品。请按物品名和来源文件选择，每次只调整所选记录。</p>',
    '<p>原值取自本地 XML，默认值仅供参考。导出会保留原文件和本局参数。</p></div>',
    '<div id="mx-report" hidden></div><div id="mx-edit" hidden><h3 id="mx-title"></h3><div id="mx-origin"></div>',
    '<div id="mx-values"></div><div id="mx-tip" aria-live="polite"></div>',
    '<div class="mx-bar"><button class="btn" id="mx-remove">移除此项</button><button class="btn" id="mx-reset">重置输入</button>',
    '<button class="btn soft" id="mx-add">加入清单</button></div></div></section></div>',
    '<div id="mx-status" role="status"></div><div class="mx-bar mx-actions"><strong id="mx-total"></strong>',
    '<button class="btn" id="mx-undo">撤销</button><button class="btn" id="mx-redo">重做</button><button class="btn" id="mx-clear">清空</button>',
    '<button class="btn soft" id="mx-review">核对差异</button><button class="btn" id="mx-verify" title="选择含 magic-project.json 的目录">核对副本…</button>',
    '<button class="btn" id="mx-bundle">暂存到整合</button><button class="btn primary" id="mx-export">导出副本</button></div></section>'
  ].join('');
  window.CTWMagicCopies=({dialog,escape,invoke,xmlBundle,active})=>{
    let draft=new Map(),undo=[],redo=[];
    function refresh(){
      if(!active())return;
      const bar=document.querySelector('#main .page-heading .heading-actions');
      if(!bar)return;
      let button=bar.querySelector('[data-magic-copy]');
      if(!button){
        button=document.createElement('button');button.className='btn soft';
        button.dataset.magicCopy='';button.onclick=()=>{if(active())open();};
        bar.append(button);
      }
      const label=draft.size?'法术副本 · '+draft.size:'法术副本…';
      if(button.textContent!==label)button.textContent=label;
    }
    // Transfer fills one pending input only. Keep all previously queued
    // fields and require the same Add → Review workflow as manual changes.
    async function transfer({multiplier,token=null,pid=null,original=null,target=null,current}){
      if(!current())return;
      const r=await invoke('prepare_portal_duration_copy',{token,multiplier});
      if(!current())return;
      if(!r?.ok)throw Error(r?.error||'普通门副本准备失败。');
      const c=r.change,value=r.original*multiplier;
      if(r.read_only!==true||r.applied!==false||r.verified_rollback!==true||!hash(r.revision)||
         r.pid!==pid||r.token!==token||r.multiplier!==multiplier||!natural(r.original)||!r.original||
         !natural(r.target)||r.target<1||r.target>2147483647||r.target===r.original||
         Math.abs(value-r.target)>Number.EPSILON*2*value||token!==null&&(original!==r.original||target!==r.target)||
         c?.spell!=='magic_portal'||c.item!=='mportal'||c.field!=='time'||parsed(c.before,'int')!==r.original||
         c.after!==String(r.target))throw Error('时长、倍率与普通门来源不一致，请重新核对。');
      const data=await invoke('get_magic_copy_catalog');
      if(!current())return;
      if(!data?.ok)throw Error(data?.error||'法术目录读取失败。');
      const catalog=catalogFrom(data);
      if(!valid(c,catalog)||catalog.rows.filter(v=>v.item===c.item&&v.spell===c.spell).length!==1||
          [...draft.values()].some(v=>!valid(v,catalog)))throw Error('文件或已有清单来源已变化，请重新打开法术副本。');
      if(draft.has(fieldKey(c)))throw Error('法术副本中已有普通门时长，请先核对或移除该项。');
      window.navigate('magic','');
      if(active())await open({data,catalog,change:c,multiplier});
    }
    async function open(transfer=null){
      dialog('法术副本',panel);
      const host=document.getElementById('magic-copy'),el=k=>host.querySelector('#mx-'+k);
      const current=()=>host.isConnected&&active();
      let catalog,filtered=[],selected=null,checked=null,exportable=false,busy=true,dirty=false,stale=false;
      const changesFor=row=>row.fields.map(f=>draft.get(fieldKey(row,f.name))).filter(Boolean);
      const origin=row=>row.file+' · 第 '+(row.index+1)+' 条';
      const mark=(message,warn=false)=>{
        el('status').textContent=message;el('status').title=message;
        el('status').classList.toggle('gold',warn);
      };
      const bundleAction=xmlBundle.link(el('bundle'),()=>checked?.document,mark);
      function controls(){
        const frozen=busy||!catalog;
        for(const k of ['search','file','filter','import','undo','redo','clear','review','verify','export'])el(k).disabled=frozen||dirty;
        el('undo').disabled||=!undo.length;
        el('redo').disabled||=!redo.length;
        el('review').disabled||=!draft.size||stale;
        el('clear').disabled||=!draft.size;
        el('verify').disabled||=!checked;
        bundleAction(frozen||dirty||stale||!current());
        el('export').disabled||=!exportable;
        el('list').inert=el('edit').inert=frozen||stale;
      }
      function entered(){
        const edits=[];
        let invalid=false;
        for(const f of selected.fields){
          if(f.reason)continue;
          const input=el('value-'+f.name),after=input.value||f.value;
          const n=parsed(after,f.kind);
          input.setAttribute('aria-invalid',String(n===null));
          if(n===null){invalid=true;continue;}
          if(n===parsed(f.value,f.kind))continue;
          const {file,file_revision,item,index,spell}=selected;
          edits.push({file,file_revision,item,index,spell,field:f.name,before:f.value,after});
        }
        return invalid?null:edits;
      }
      function syncInput(){
        if(!selected){dirty=false;controls();return;}
        const edits=entered(),prior=changesFor(selected);
        dirty=!edits||edits.length!==prior.length||edits.some(c=>draft.get(fieldKey(c))?.after!==c.after);
        const full=edits&&draft.size-prior.length+edits.length>4096;
        el('add').disabled=!dirty||!edits||full;
        el('add').textContent=prior.length?(edits?.length===0?'恢复原值':'更新清单'):'加入清单';
        el('reset').disabled=!dirty;el('remove').disabled=dirty||!prior.length;
        el('tip').textContent=!edits?'整数限 0 至 2147483647。小数可带负号，均不接受指数。':
          full?'清单最多可含 4096 个参数。':dirty?'请先保存或重置本次输入，再选择其他物品。':
          catalog.spells.get(selected.spell)>1?'同一法术还有其他物品，本次只改这一条。':'留空保留原文件的值。';
        controls();
      }
      function edit(row){
        selected=row;el('edit').hidden=!row;
        el('report').hidden=!!row||!checked;
        el('empty').hidden=!!row||!!checked;
        el('edit').parentElement.scrollTop=0;
        if(!row){
          if(checked){
            const doc=checked.document.project;
            el('report').innerHTML='<h3>已核对 '+checked.files+' 份 XML</h3>'+
              '<p>共 '+checked.entries+' 个物品，'+checked.fields+' 个参数。点击左侧物品可继续调整。</p>'+
              doc.files.map(f=>'<section><b>'+escape(f.file)+'</b>'+
              doc.changes.filter(c=>c.file===f.file).map(c=>{
                const r=catalog.byKey.get(key(c)),field=r.fields.find(v=>v.name===c.field);
                return '<div class="mx-diff"><span>'+escape(r.title+' · '+r.item+' #'+(r.index+1)+' · '+field.label)+'</span>'+
                  '<b>'+escape(c.before)+' → '+escape(c.after)+'</b></div>';
              }).join('')+'</section>').join('');
          }else el('report').replaceChildren();
        }else{
          el('title').textContent=row.title+' · '+row.item;
          el('origin').textContent=origin(row)+' · '+row.spell;
          el('values').innerHTML='<span>参数</span><span>默认值</span><span>原文件</span><span>副本值</span>'+
            row.fields.map(f=>{
              const value=draft.get(fieldKey(row,f.name))?.after??f.value;
              const inputId='mx-value-'+f.name;
              const field=f.reason?'<span class="mx-locked">'+escape(f.reason)+'</span>':
                '<input autocomplete="off" inputmode="'+(f.kind==='int'?'numeric':'decimal')+'" id="'+inputId+'" value="'+escape(value)+'">';
              const label=escape(f.label)+'<small>'+escape(f.name)+'</small>';
              return (f.reason?'<div>'+label+'</div>':'<label for="'+inputId+'">'+label+'</label>')+
                '<span>'+escape(String(f.default))+'</span><b>'+escape(f.value??'—')+'</b>'+field;
            }).join('');
        }
        syncInput();
      }
      function render(reset=true){
        const q=el('search').value.trim().toLowerCase(),file=el('file').value,mode=el('filter').value;
        const list=el('list'),scroll=reset?0:list.scrollTop;
        const changes=[...draft.values()],entries=new Set(changes.map(key)).size;
        stale=changes.some(c=>!valid(c,catalog));
        filtered=catalog.rows.filter(row=>{
          if(file&&row.file!==file||mode==='draft'&&(stale||!changesFor(row).length)||
            mode==='multiple'&&catalog.spells.get(row.spell)===1||mode==='protected'&&!row.fields.some(f=>f.reason))return false;
          return !q||[row.title,row.spell,row.item,row.file,...row.fields.flatMap(f=>[f.name,f.label])].some(s=>s.toLowerCase().includes(q));
        });
        if(stale||!filtered.includes(selected))selected=null;
        list.innerHTML=filtered.map((r,i)=>{
          const n=stale?0:changesFor(r).length;
          return '<button class="mx-row" data-mx-row="'+i+'" aria-pressed="'+(selected===r)+'" title="'+escape(origin(r))+'">'+
            '<span><b>'+escape(r.title)+'</b> '+escape(r.item)+'<small>'+escape(origin(r))+'</small></span>'+
            (n?'<em>已改 '+n+' 项</em>':r.fields.some(f=>f.reason)?'<small>含保留项</small>':'')+'</button>';
        }).join('')||'<div class="empty-state">没有匹配的法术物品</div>';
        list.scrollTop=scroll;
        el('filter').options[1].textContent='已加入清单 ('+entries+')';
        el('matches').textContent=filtered.length+' / '+catalog.rows.length+' 项';
        el('total').textContent=entries+' 个物品 · '+draft.size+' 个参数 · '+new Set(changes.map(c=>c.file)).size+' 份 XML';
        if(stale)mark('来源已变化。请清空旧清单或导入与当前文件相符的清单。',true);
        edit(selected);refresh();
      }
      function replace(next,remember=true){
        if(remember){undo.push(draft);undo=undo.slice(-32);redo=[];}
        draft=next;checked=null;exportable=false;mark('');render(false);
      }
      function save(edits){
        if(!selected||!edits||stale||busy||!current())return;
        const next=new Map(draft);
        for(const c of changesFor(selected))next.delete(fieldKey(c));
        for(const c of edits)next.set(fieldKey(c),c);
        replace(next);
      }
      el('list').onclick=e=>{
        const b=e.target.closest('[data-mx-row]');
        if(!b||!current()||busy||stale)return;
        if(dirty){el('tip').textContent='本次输入尚未保存，请先加入清单或重置。';return;}
        for(const n of el('list').querySelectorAll('[data-mx-row]'))n.setAttribute('aria-pressed',String(n===b));
        edit(filtered[Number(b.dataset.mxRow)]);
      };
      el('values').oninput=syncInput;
      el('reset').onclick=()=>edit(selected);
      el('add').onclick=()=>{if(!el('add').disabled)save(entered());};
      el('remove').onclick=()=>save([]);
      el('clear').onclick=()=>{if(stale)el('filter').value='';replace(new Map());};
      el('undo').onclick=()=>{redo.push(draft);replace(undo.pop(),false);};
      el('redo').onclick=()=>{undo.push(draft);replace(redo.pop(),false);};
      el('search').oninput=el('file').onchange=el('filter').onchange=()=>render();
      async function run(action,file){
        if(busy||dirty||!current()||!catalog||el(action).disabled)return;
        const prior=checked,changes=[...draft.values()];
        busy=true;
        if(action==='review'||action==='import'){checked=null;exportable=false;edit(selected);}
        if(action==='export')exportable=false;
        controls();mark(action==='verify'?'请选择含 magic-project.json 的目录…':
          action==='export'?'正在导出并回读副本…':'正在按原文件复核参数…');
        try{
          if(file&&file.size>2097152)throw Error('法术清单超过 2 MiB');
          const document=file?await file.text():null;
          if(!current())return;
          const r=action==='verify'?await invoke('verify_magic_copy',{revision:prior.revision}):
            action==='export'?await invoke('export_magic_copy',{document:JSON.stringify(prior.document)}):
            await invoke('preview_magic_copy',{changes:file?null:changes,document});
          if(!current())return;
          if(action==='verify'&&r?.cancelled===true&&r.ok===false){mark('已取消核对，清单保持不变。');return;}
          if(!r?.ok)throw Error(r?.error||'法术副本核对失败。');
          if(action==='verify'||action==='export'){
            if(!summaryMatches(r,prior))throw Error('副本结果与当前预览不一致。');
            if(action==='export'){
              if(typeof r.folder!=='string'||!r.folder||typeof r.project_path!=='string'||
                r.project_path.replaceAll('\\','/')!==r.folder.replaceAll('\\','/')+'/magic-project.json')
                throw Error('导出目录和清单不一致。');
              mark('已导出并核对 '+r.files+' 份 XML · '+r.project_path);
            }else mark('副本一致 · '+r.files+' 份 XML · '+r.fields+' 个参数变更');
            return;
          }
          if(!checkPreview(r,catalog,file?null:draft))throw Error('清单、来源或变更与目录不一致，请重新打开。');
          el('search').value='';el('file').value='';el('filter').value='draft';selected=null;
          if(file)replace(new Map(r.document.project.changes.map(c=>[fieldKey(c),c])));
          checked=r;exportable=true;render();
          mark((file?'已导入并核对':'已核对')+' '+r.entries+' 个物品 · '+r.fields+' 个参数 · 逐字节回退通过');
        }catch(e){
          if(current()){
            if(action==='export'){checked=null;edit(selected);}
            mark(String(e?.message||e),true);
          }
        }finally{busy=false;if(current())controls();}
      }
      el('import').onclick=()=>el('upload').click();
      el('upload').onchange=()=>{
        const file=el('upload').files?.[0];el('upload').value='';
        if(file)run('import',file);
      };
      for(const k of ['review','export','verify'])el(k).onclick=()=>run(k);
      controls();mark('正在读取法术定义…');
      try{
        const r=transfer?.data??await invoke('get_magic_copy_catalog');
        if(!current())return;
        if(!r?.ok)throw Error(r?.error||'法术目录读取失败。');
        catalog=transfer?.catalog??catalogFrom(r);
        for(const file of catalog.files.keys())el('file').add(new Option(file,file));
        el('summary').textContent=r.spells+' 种法术，'+r.entries+' 个物品。可调整 '+catalog.editable+' 个参数，保留 '+
          (catalog.fields-catalog.editable)+' 个参数。';
        mark('已读取 '+r.files+' 份物品文件 · '+catalog.files.size+' 份包含支持的法术');
        if(transfer){
          const c=transfer.change;
          selected=catalog.byKey.get(key(c));
          el('search').value=c.item;el('file').value=c.file;
          render();
          el('value-time').value=c.after;
          syncInput();
          mark('普通门 '+c.before+' 秒 × '+transfer.multiplier+' → '+c.after+' 秒。尚未加入清单，现有门不变。');
        }else render();
      }catch(e){if(current())mark(String(e?.message||e),true);}
      finally{busy=false;if(current())controls();}
    }
    return {refresh,transfer};
  };
})();
