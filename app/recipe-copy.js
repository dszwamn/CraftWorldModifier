// Session-local selection, independent of the XML sync and live recipe save.
(() => {
  'use strict';
  const hash=v=>typeof v==='string'&&/^[a-f0-9]{64}$/.test(v);
  const key=r=>JSON.stringify([r.file,r.index]);
  const same=(a,b)=>a.length===b.length && a.every((v,i)=>v===b[i]);
  const material=v=>typeof v==='string'&&v.length<=512&&(v===''||/^[\p{L}\p{N}_]+(?:[-.:][\p{L}\p{N}_]+)*$/u.test(v));
  const grid=g=>Array.isArray(g)&&g.length===9&&g.every(material);
  const quantity=n=>Number.isInteger(n)&&n>0&&n<=1000000;
  const validYield=r=>(r.output_count===undefined&&r.before_output_count===undefined)||
    (quantity(r.output_count)&&quantity(r.before_output_count)&&r.output_count!==r.before_output_count);
  const count=r=>r.after.filter((v,i)=>v!==r.before[i]).length+Number(r.output_count!==r.before_output_count);
  const match=(a,b)=>!!a&&!!b&&a.id===b.id&&a.file===b.file&&a.index===b.index&&a.file_revision===b.file_revision;
  const valid=r=>r?.file&&r.id&&hash(r.file_revision)&&Number.isSafeInteger(r.index)&&r.index>=0;
  const equals=(a,b)=>match(a,b)&&same(a.before,b.before)&&same(a.after,b.after)&&
    a.output_count===b.output_count&&a.before_output_count===b.before_output_count;
  const reviewed=r=>r?.ok===true && r.read_only===true && r.verified_rollback===true && hash(r.revision);
  const projectOk=(r,wanted)=>{
    const p=r?.document?.project;
    if(!reviewed(r)||r.document?.revision!==r.revision||p?.format!=='ctw-recipe-copy/1'||
        !Array.isArray(p.changes)||!p.changes.length||p.changes.length>128||!Array.isArray(p.files))return false;
    const changes=new Map(),files=new Map();
    let total=0;
    for(const row of p.changes){
      if(!valid(row)||!grid(row.before)||!grid(row.after)||!validYield(row)||!count(row)||changes.has(key(row)))return false;
      const group=files.get(row.file)||{sha:row.file_revision,edited:0};
      if(group.sha!==row.file_revision)return false;
      group.edited++;files.set(row.file,group);
      changes.set(key(row),row);total+=count(row);
    }
    for(const f of p.files){
      const expected=files.get(f.file);
      if(!expected||expected.sha!==f.original||f.edited!==expected.edited||!hash(f.copy)||f.copy===f.original||
        !Number.isSafeInteger(f.total)||f.total<f.edited)return false;
      files.delete(f.file);
    }
    return !files.size&&total===p.changed_cells&&(!wanted||wanted.length===changes.size&&wanted.every(row=>equals(row,changes.get(key(row)))));
  };
  window.CTWRecipeCopies=({dialog,escape,invoke,xmlBundle,paint,active,read,edit})=>{
    let rows=[],undo=[],redo=[],version=0,working=false;
    const lookup=r=>r&&rows.find(c=>key(c)===key(r));
    const request=()=>{
      const {source:r,values:v,amount}=read();
      if(!valid(r)||!grid(r.fileGrid)||!grid(v)||!quantity(amount)||!quantity(r.fileCount))return null;
      return {file:r.file,index:r.index,id:r.id,file_revision:r.file_revision,before:r.fileGrid.slice(),after:v.slice(),
        ...(amount===r.fileCount?{}:{before_output_count:r.fileCount,output_count:amount})};
    };
    function set(next,remember=true){
      if(remember){undo.push(rows);undo=undo.slice(-32);redo=[];}
      rows=next;version++;paint();
    }
    function refresh(){
      const button=document.querySelector('[data-rc-add]'),open=document.querySelector('[data-rc-open]');
      if(!button||!open)return;
      const r=request(),prior=lookup(r),stale=prior&&!match(prior,r);
      open.textContent='副本清单'+(rows.length?' · '+rows.length:'');
      button.disabled=working||!r||!count(r)||!!stale||!!prior&&equals(prior,r)||!prior&&rows.length>=128;
      button.textContent=stale?'来源变化':prior?equals(prior,r)?'已加入':'更新副本':'加入副本';
      button.title=stale?'清单中的原始文件已变化，请先移除旧条目':'仅暂存当前材料与产量，导出时保留本机原文件';
    }
    function add(){
      if(working||!active())return;
      const row=request(),prior=lookup(row);
      if(!row||!count(row)||prior&&(!match(prior,row)||equals(prior,row))||!prior&&rows.length>=128)return;
      set(prior?rows.map(c=>c===prior?row:c):[...rows,row]);
    }
    function open(){
      if(!active()||working)return;
      dialog('配方副本清单',`<section id="recipe-copy">
        <div class="rc-line"><strong id="rc-total"></strong><button class="btn" id="rc-undo">撤销</button>
          <button class="btn" id="rc-redo">重做</button><button class="btn" id="rc-import">导入清单…</button>
          <input id="rc-file" type="file" accept=".json,application/json" hidden></div>
        <div id="rc-list"></div>
        <div id="rc-status" role="status"></div>
        <div class="rc-line"><button class="btn" id="rc-clear">清空清单</button>
          <button class="btn soft" id="rc-preview">核对差异</button>
          <button class="btn" id="rc-verify" title="选择包含 recipe-project.json 的目录，逐一核对 XML 副本">核对副本…</button>
          <button class="btn" id="rc-bundle">暂存到整合</button>
          <button class="btn primary" id="rc-export">导出副本</button></div>
        <div class="help">导出保留原目录结构。核对差异或导入清单后，可选择含 recipe-project.json 的副本目录复核。导入可撤销，原文件和游戏均不改变。</div>
      </section>`);
      const host=document.getElementById('recipe-copy'),el=k=>host.querySelector('#rc-'+k);
      const isCurrent=()=>host.isConnected&&active();
      const say=(msg,warn=false)=>{el('status').textContent=msg;el('status').classList.toggle('gold',warn);};
      let checked=null,review=null;
      const bundleAction=xmlBundle.link(el('bundle'),()=>review?.document,say);
      function controls(){
        el('undo').disabled=working||!undo.length;el('redo').disabled=working||!redo.length;
        el('clear').disabled=el('preview').disabled=working||!rows.length;
        el('export').disabled=working||!checked;el('import').disabled=working;
        el('verify').disabled=working||!review;
        bundleAction(working||!isCurrent());
        el('list').inert=working;
        refresh();
      }
      function render(){
        const total=new Set(rows.map(r=>r.file)).size;
        const cells=rows.reduce((n,r)=>n+count(r),0);
        el('total').textContent=rows.length+' 条配方 · '+cells+(rows.some(r=>r.output_count)?' 处':' 格')+' · '+total+' 个文件';
        el('list').innerHTML=rows.map((r,i)=>{
          const lines=r.after.map((v,k)=>v===r.before[k]?'':`<div><span>第 ${k+1} 格</span><b>${escape(r.before[k]||'空')} → ${escape(v||'空')}</b></div>`).join('');
          return `<div class="rc-card"><div class="rc-line">
            <strong>${escape(r.id)} <small>${escape(r.file)} · 第 ${r.index+1} 条</small></strong>
            <button class="btn soft" data-rc-edit="${i}">回到九宫格</button><button class="btn" data-rc-remove="${i}">移除</button></div>
            <div class="rc-edits">${lines}${r.output_count?'<div><span>每次产出</span><b>'+r.before_output_count+' → '+r.output_count+'</b></div>':''}</div></div>`;
        }).join('')||'<p class="help">调整材料或产出数量后点“加入副本”，或导入已有的清单。</p>';
        controls();
      }
      function replace(next,remember=true){
        checked=review=null;say('');set(next,remember);render();
      }
      el('list').onclick=e=>{
        const button=e.target.closest('[data-rc-edit],[data-rc-remove]');
        if(!button||working)return;
        const i=Number(button.dataset.rcEdit??button.dataset.rcRemove);
        if(button.hasAttribute('data-rc-edit')){
          if(!edit(rows[i]))return say('原配方或来源已变化，请刷新目录。',true);
          host.closest('.dialog-overlay')?.remove();return;
        }
        replace(rows.filter((_,n)=>n!==i));
      };
      el('clear').onclick=()=>replace([]);
      el('undo').onclick=()=>{if(!working&&undo.length){redo.push(rows);replace(undo.pop(),false);}};
      el('redo').onclick=()=>{if(!working&&redo.length){undo.push(rows);replace(redo.pop(),false);}};
      async function run(file,exporting){
        if(working||!isCurrent()||exporting&&!checked)return;
        const pending=checked,captured=version,changes=rows;
        const ok=()=>captured===version&&isCurrent();
        working=true;checked=review=null;controls();say(exporting?'正在重读源文件并导出…':'正在复核原配方、材料和副本…');
        try{
          if(file&&file.size>2097152)throw Error('清单超过 2 MB');
          const doc=file?await file.text():null;
          if(!ok())return;
          if(exporting){
            const r=await invoke('export_recipe_copy',{changes,revision:pending.revision});
            if(!ok())return;
            if(!r?.ok)throw Error(r?.error||'导出失败');
            const plan=pending.document.project;
            if(!reviewed(r)||r.revision!==pending.revision||!r.project_path||!r.folder||!Array.isArray(r.files)||
              r.files.length!==plan.files.length||r.changed_recipes!==changes.length||r.changed_cells!==plan.changed_cells||
              !plan.files.every(item=>r.files.some(path=>path.replaceAll('\\','/')===item.file)))
              throw Error('导出结果与预览不一致，请重新核对。');
            review=pending;
            say('已导出 '+r.files.length+' 个副本 · '+r.project_path);return;
          }
          const r=await invoke('preview_recipe_copy',{changes:file?null:changes,document:doc});
          if(!ok())return;
          if(!r?.ok)throw Error(r?.error||'副本核对失败');
          if(!projectOk(r,file?null:changes))throw Error('来源、材料或副本摘要不一致。');
          const project=r.document.project;
          if(file){set(project.changes);render();}
          checked=review=r;
          const kept=project.files.reduce((n,f)=>n+f.total-f.edited,0);
          say((file?'已导入并核对':'已核对')+' '+rows.length+' 条配方 · 另 '+kept+' 条未改 · 逐字节回退通过');
        }catch(e){if(isCurrent())say(String(e?.message||e),true);}
        finally{working=false;if(isCurrent())controls();else refresh();}
      }
      el('verify').onclick=async()=>{
        if(working||!isCurrent()||!review)return;
        const pending=review,captured=version,plan=pending.document.project;
        const current=()=>isCurrent()&&captured===version&&pending===review;
        working=true;controls();say('请选择包含 recipe-project.json 的配方副本目录…');
        try{
          const r=await invoke('verify_recipe_copy',{revision:pending.revision});
          if(!current())return;
          if(r?.cancelled===true&&r.ok===false){say('已取消核对，清单保持不变。');return;}
          if(!r?.ok)throw Error(r?.error||'副本核对失败');
          const kept=plan.files.reduce((n,f)=>n+f.total-f.edited,0);
          if(!reviewed(r)||r.revision!==pending.revision||r.verified_files!==plan.files.length||
             !Number.isSafeInteger(r.verified_bytes)||r.verified_bytes<=0||r.unchanged!==kept||
             r.changed_recipes!==rows.length||r.changed_cells!==plan.changed_cells)
            throw Error('副本核对结果与当前清单不一致。');
          say('副本一致 · '+r.verified_files+' 个 XML · '+rows.length+' 条配方共 '+plan.changed_cells+' 处变更 · 另 '+kept+' 条未改');
        }catch(e){
          if(current()){checked=null;say(String(e?.message||e),true);}
        }finally{working=false;if(isCurrent())controls();else refresh();}
      };
      el('preview').onclick=()=>run(null,false);
      el('export').onclick=()=>run(null,true);
      el('import').onclick=()=>el('file').click();
      el('file').onchange=()=>{const file=el('file').files?.[0];el('file').value='';if(file)run(file,false);};
      render();
    }
    window.addEventListener('click',e=>{
      const b=e.target.closest('[data-rc-add],[data-rc-open]');
      if(!b||b.disabled||!active())return;
      e.preventDefault();e.stopImmediatePropagation();
      if(b.hasAttribute('data-rc-add'))add();
      else open();
    },true);
    return {refresh};
  };
})();
