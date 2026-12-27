// The retained layout is a plan. Export only after the user reviews a
// second, independently rebuilt whole-file candidate.
(() => {
  'use strict';
  const names=new Map([['dragon_egg','龙蛋'],['scroll_chest','卷轴宝箱'],['mana_expander','魔法储存器'],['staging','脚手架']]);
  const number=n=>Number.isSafeInteger(n)&&n>=0;
  const positive=n=>number(n)&&n>0;
  const hash=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
  const norm=s=>typeof s==='string'?s.replaceAll('\\','/'):'';
  const receipt=r=>r?.ok===true&&r.read_only===true&&r.isolated===true&&r.loaded_in_game===false&&hash(r.revision);
  const directory=path=>{
    const dir=norm(path);
    return dir.trim()&&!dir.includes('\0')&&!dir.endsWith('/')&&!dir.split('/').some(part=>/[. ]$/.test(part))?dir:'';
  };
  const directoryKey=dir=>norm(dir).replace(/^\/\/\?\//,'').replace(/\/+/g,'/').toLowerCase();
  // Object keys may be serialized in a different order inside a removal manifest.
  const same=(a,b)=>a===b||!!a&&!!b&&typeof a==='object'&&typeof b==='object'&&
    Array.isArray(a)===Array.isArray(b)&&Object.keys(a).length===Object.keys(b).length&&
    Object.keys(a).every(k=>Object.hasOwn(b,k)&&same(a[k],b[k]));
  function checkProject(p,bad){
    const l=p?.layout,f=p?.proof,s=l?.selection,a=p?.origins,rows=f?.rows;
    if(p?.format!=='ctw-object-placement/1'||p.loaded_in_game!==false||p.marker_origin!=='copy'||
       !['copy','batch'].includes(p.kind)||l?.format!=='ctw-object-layout/1'||!s||s.template||
       !/^game\d+\.sav$/i.test(p.file)||l.file!==p.file||
       ![l.revision,l.source_sha256,l.copy_sha256,p.result_sha256].every(hash)||
       new Set([l.source_sha256,l.copy_sha256,p.result_sha256]).size!==3||
       f?.restored_sha256!==l.source_sha256||![p.width,p.height,p.stock,p.technologies,p.original_bytes,p.result_bytes,
          f.first,f.next,f.original,f.added_bytes].every(positive)||p.original_bytes<8||
       p.result_bytes!==p.original_bytes+f.added_bytes||p.result_bytes>64*1024*1024||
       p.width>1000||p.height>1000||p.width*p.height>200000||
       ![f.rooms,f.residents,f.creatures,f.globals,f.ground,f.quests,f.links].every(number)||
       !Array.isArray(rows)||!rows.length||rows.length>512||f.original+rows.length>20000||
       f.next!==f.first+rows.length||f.next>=2147483647||!Array.isArray(a)||a.length!==rows.length)bad();
    const cell=c=>Array.isArray(c)&&c.length===2&&c.every(number)&&c[0]<p.width&&c[1]<p.height;
    const targets=new Set(),sources=new Set(),b=s.batch;
    if(!a.every(cell))bad();
    const left=Math.min(...a.map(v=>v[0])),top=Math.min(...a.map(v=>v[1]));
    if(p.kind==='copy'){
      if(b||!Array.isArray(s.serials)||s.serials.length!==rows.length||!cell([s.left,s.top]))bad();
    }else if(!b||s.serials||!cell([b.col,b.row])||b.count!==rows.length||b.count>16||
        !positive(b.spacing)||b.spacing>12||!names.has(b.id))bad();
    rows.forEach((v,i)=>{
      if(!v||!names.has(v.id)||!positive(v.source)||v.source>=f.first||v.serial!==f.first+i||
          !cell([v.col,v.row])||targets.has(v.row*p.width+v.col))bad();
      targets.add(v.row*p.width+v.col);
      sources.add(v.source);
      if(b){
        const columns=Math.ceil(Math.sqrt(b.count));
        if(v.id!==b.id||v.col!==b.col+i%columns*b.spacing||v.row!==b.row+Math.floor(i/columns)*b.spacing||
           a[i][0]!==a[0][0]||a[i][1]!==a[0][1])bad();
      }else if(v.source!==s.serials[i]||v.col!==s.left+a[i][0]-left||v.row!==s.top+a[i][1]-top)bad();
    });
    if(sources.size!==(b?1:rows.length)||sources.size>f.original||
       a.some(([x,y])=>targets.has(y*p.width+x)))bad();
  }
  function verify(r,prior,saved,preview){
    const bad=()=>{throw Error(r?.error||'对象副本、布局或核对结果不符。请重新核对。');};
    if(!receipt(r))bad();
    const p=r.project;
    checkProject(p,bad);
    const l=p.layout;
    if(prior&&(r.id!==prior.id||r.stamp!==prior.stamp||prior.step!==1||prior.pending!==null||
       (prior.layout_kind??'copy')!==p.kind||l.revision!==prior.layout_revision||p.file!==prior.file||
       l.source_sha256!==prior.source_sha256||l.copy_sha256!==prior.copy_sha256||
       p.original_bytes!==prior.files.find(v=>v.name===p.file)?.size))bad();
    if(preview&&(preview.revision!==r.revision||!same(preview.project,p)))bad();
    if(saved){
      const dir=directory(r.path);
      if(!dir||norm(r.original_path)!==dir+'/original/'+p.file||norm(r.save_path)!==dir+'/applied/'+p.file||
        norm(r.project_path)!==dir+'/placement.json')bad();
    }else if(r.path!=null||r.save_path!=null||r.original_path!=null||r.project_path!=null)bad();
    return p;
  }
  function verifyRemoval(r,parent,serials){
    const bad=()=>{throw Error(r?.error||'移除副本与原件、勾选编号或还原结果不符。请重新核对。');};
    const m=r?.project,p=m?.parent,ids=m?.removed,dir=directory(r?.path);
    if(!receipt(r)||m?.format!=='ctw-object-removal/1'||m.loaded_in_game!==false||
       !hash(m.parent_revision)||m.parent_revision===r.revision||!dir)bad();
    checkProject(p,bad);
    if(parent&&(m.parent_revision!==parent.revision||!same(p,parent.project)||!same(ids,serials)||
       directoryKey(dir)===directoryKey(parent.path)))bad();
    const f=p.proof;
    if(m.file!==p.file||norm(r.original_path)!==dir+'/original/'+p.file||
       norm(r.added_path)!==dir+'/added/'+p.file||norm(r.save_path)!==dir+'/applied/'+p.file||
       norm(r.project_path)!==dir+'/removal.json'||!Array.isArray(ids)||!ids.length||ids.length>f.rows.length||
       ids.some((n,i)=>!positive(n)||n<f.first||n>=f.next||(i>0&&n<=ids[i-1]))||
       m.retained!==f.original+f.rows.length-ids.length||m.stock!==p.stock||m.technologies!==p.technologies||
       !positive(m.result_bytes)||!hash(m.result_sha256))bad();
    const all=ids.length===f.rows.length;
    if(m.original_restored!==all||(all?
       m.result_bytes!==p.original_bytes||m.result_sha256!==p.layout.source_sha256:
       m.result_bytes<=p.original_bytes||m.result_bytes>=p.result_bytes||
       [p.layout.source_sha256,p.layout.copy_sha256,p.result_sha256].includes(m.result_sha256)))bad();
    return m;
  }

  window.CTWSlotPlacement=({root,button,prior,result,invoke,row,active})=>{
    const removal=!prior&&result?.project?.format==='ctw-object-removal/1'?verifyRemoval(result):null;
    const p=removal?removal.parent:verify(result,prior,!prior),f=p.proof;
    const host=document.createElement('section');
    host.className='ss-compare ss-placement';
    host.innerHTML=`<div class="sp-line sp-head"><strong></strong>
       <button class="btn primary" id="slp-export">另存对象副本</button>
       <button class="btn" id="sc-back"></button></div>
       <p class="help"></p>
       <div class="sp-scroll"><table class="v2-table"><thead><tr>
         <th>原序号</th><th>对象</th><th>原位置</th><th>新位置</th><th>副本序号</th>
       </tr></thead><tbody></tbody></table></div>
       <div class="help slp-info"></div>
       <div class="help" id="slp-note" role="status"></div>`;
    const q=s=>host.querySelector(s),back=q('#sc-back'),save=q('#slp-export'),note=q('#slp-note');
    const here=()=>active()&&host.isConnected&&root.isConnected&&root.hidden;
    const status=(s,error=false)=>{note.textContent=s;note.classList.toggle('gold',error);};
    q('strong').textContent='对象副本 · '+p.file+' · '+f.original+' → '+(f.original+f.rows.length)+' 条';
    back.textContent=prior?'返回副本槽':'返回列表';
    q('p').textContent='新增 '+f.rows.length+' 条，保留原有状态。居民 '+f.residents+' · 生物 '+f.creatures+
      ' · 地面物品 '+f.ground+' · 任务 '+f.quests+' · 库存 '+p.stock+' · 科技 '+p.technologies+' 均未改变。';
    const rows=f.rows.map((v,i)=>{
      const tr=row(q('tbody'),['#'+v.source,names.get(v.id),p.origins[i].join(', '),v.col+', '+v.row,'#'+v.serial]);
      tr.dataset.addedObject=String(v.serial);tr.title=v.id;
      return tr;
    });
    q('.slp-info').textContent='取出新增记录后可逐字节还原。编号和标记仅在副本中核对，未验证游戏载入和重进。';
    function showPath(line,label,file,id){
      const path=document.createElement('code'),copy=document.createElement('button');
      path.id=id;path.textContent=path.title=file;
      if(line!==note)path.style.cssText='flex:1;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis;user-select:text';
      copy.className='btn';copy.textContent='复制路径';
      copy.onclick=async()=>{
        try{await navigator.clipboard.writeText(file);copy.textContent='已复制';}
        catch{
          if(!here())return;
          const range=document.createRange(),sel=window.getSelection();
          range.selectNodeContents(path);sel.removeAllRanges();sel.addRange(range);copy.textContent='按 Ctrl+C';
        }
      };
      line.replaceChildren(label,path,copy);
    }
    function showRemoved(m){
      const removed=new Set(m.removed);
      q('strong').textContent='移除后副本 · '+p.file+' · 已移除 '+removed.size+' 条 · 共保留 '+m.retained+' 条';
      q('p').textContent=(m.original_restored?'已全部移除，逐字节还原原件。':'保留新增对象 '+(f.rows.length-removed.size)+' 条。')+
        '原件和新增对象副本均保留。库存 '+m.stock+' · 科技 '+m.technologies+' 未改变。';
      q('thead tr').cells[5].textContent='移除结果';
      rows.forEach((tr,i)=>{tr.cells[5].textContent=removed.has(f.rows[i].serial)?'已移除':'保留';});
    }
    function done(r){
      save.hidden=true;
      status('');
      showPath(note,prior?'已另存':'复核通过',r.save_path,'slp-path');
      const head=document.createElement('th');
      q('thead tr').append(head);
      for(const tr of rows)tr.insertCell();
      if(removal){showRemoved(removal);return;}

      // Only a verified placement can supply the directory, revision and new IDs.
      const parent=structuredClone(r),ids=parent.project.proof.rows.map(v=>v.serial);
      head.innerHTML='<label><input type="checkbox" id="slp-all"> 全选</label>';
      const all=q('#slp-all'),remove=document.createElement('button'),count=document.createElement('span');
      remove.id='slp-remove';remove.className='btn primary';remove.textContent='移除所选并另存';
      count.className='help';back.before(count,remove);
      const picks=rows.map((tr,i)=>{
        const box=document.createElement('input');
        box.type='checkbox';box.dataset.slpPick=String(ids[i]);
        box.setAttribute('aria-label','移除新增的'+names.get(f.rows[i].id)+' #'+ids[i]);
        tr.cells[5].append(box);
        return box;
      });
      let busy=false,finished=false;
      const selected=()=>ids.filter((_,i)=>picks[i].checked);
      function error(message){
        note.classList.add('gold');
        note.firstChild.textContent=message;
      }
      function refresh(){
        const n=selected().length;
        count.textContent='已选 '+n+' / '+picks.length;
        all.checked=n===picks.length;all.indeterminate=n>0&&!all.checked;
        all.nextSibling.textContent=all.checked?' 取消全选':' 全选';
        back.disabled=all.disabled=busy;
        for(const box of picks)box.disabled=busy;
        remove.disabled=busy||!n;
      }
      all.onchange=()=>{
        if(!here()||busy||finished)return;
        for(const box of picks)box.checked=all.checked;
        refresh();
      };
      for(const box of picks)box.onchange=()=>{if(here()&&!busy&&!finished)refresh();};
      remove.onclick=async()=>{
        if(!here()||busy||finished||remove.disabled||!remove.isConnected)return;
        const serials=selected();
        if(!serials.length)return;
        if(!same(r,parent)||!same(p,parent.project)||picks.some((box,i)=>!rows[i].contains(box)||
           !host.contains(rows[i])||box.dataset.slpPick!==String(ids[i])||rows[i].dataset.addedObject!==String(ids[i]))){
          remove.disabled=true;
          return error('副本或新增编号已变化，请返回列表重新复核。');
        }
        busy=true;refresh();
        count.textContent='正在另存…';
        note.classList.remove('gold');
        note.firstChild.textContent='首次副本';
        try{
          const answer=await invoke('remove_placed_objects',{path:parent.path,revision:parent.revision,serials});
          if(!here())return;
          const m=verifyRemoval(answer,parent,serials);
          finished=true;
          remove.remove();count.remove();
          showRemoved(m);
          const line=document.createElement('div');
          line.className='sp-line help';note.after(line);
          showPath(line,'移除后副本',answer.save_path,'slp-result-path');
        }catch(e){
          if(here())error(String(e?.message||e));
        }finally{
          busy=false;
          if(here()){if(finished)back.disabled=false;else refresh();}
        }
      };
      refresh();
    }
    if(prior)status('原档和副本槽保持原样。仅另存此世界、原件和清单。');
    else done(result);
    back.onclick=()=>{
      if(!here()||back.disabled)return;
      host.remove();root.hidden=false;button.focus({preventScroll:true});
    };
    save.onclick=async()=>{
      if(!here()||!prior||save.disabled||save.hidden)return;
      back.disabled=save.disabled=true;
      status('正在从副本槽的原件重新核对并另存…');
      try{
        const r=await invoke('export_slot_placement',{id:prior.id,stamp:prior.stamp,revision:result.revision});
        if(!here())return;
        verify(r,prior,true,result);
        done(r);
      }catch(e){if(here())status(String(e?.message||e),true);}
      finally{if(here())back.disabled=save.disabled=false;}
    };
    root.hidden=true;root.after(host);back.focus();
  };
})();
