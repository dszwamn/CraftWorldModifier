// Only Rust selects the working and backup paths. A separate file for
// read-only comparison is sent as bytes, without a path or an editable plan.
(() => {
  'use strict';
  const hash=s=>typeof s==='string'&&/^[a-f0-9]{64}$/.test(s);
  const integer=n=>Number.isSafeInteger(n)&&n>=0;
  const layoutNames={copy:'复制布局',batch:'批量排布',template:'模板布局'};
  const layoutKind=r=>r.layout?(r.layout_kind===undefined?'copy':r.layout_kind):null;
  const layoutName=r=>layoutNames[layoutKind(r)];
  const basename=s=>typeof s==='string'&&/^(?:game\d+\.sav|info)(?:\.bak)?$/i.test(s);
  const summary=r=>r&&/^trial-[a-f0-9]{24}$/.test(r.id)&&/^slot\d+$/i.test(r.slot)&&
    /^game\d+\.sav$/i.test(r.file)&&hash(r.source_sha256)&&hash(r.copy_sha256)&&r.source_sha256!==r.copy_sha256&&
    integer(r.created_ms)&&r.created_ms>0&&integer(r.count)&&r.count>=2&&r.count<=512&&
    integer(r.total)&&r.total>=1&&r.total<=5&&integer(r.step)&&r.step<=r.total&&
    (r.paired===true?!r.layout&&r.total===1&&(r.earlier===null||r.earlier?.name===r.file&&
      hash(r.earlier.sha256)&&r.earlier.sha256!==r.source_sha256&&size(r.earlier.size)&&r.earlier.size>=8):
      (r.paired===false||r.paired===undefined)&&r.earlier==null)&&
    (r.layout===null?r.layout_revision===null&&r.layout_kind==null:r.layout?.name==='objects.json'&&r.total===1&&
      typeof layoutKind(r)==='string'&&Object.hasOwn(layoutNames,layoutKind(r))&&
      hash(r.layout_revision)&&hash(r.layout.sha256)&&r.layout.sha256!==r.copy_sha256&&size(r.layout.size));
  const base=r=>r.layout||r.files.find(e=>e.name===r.file);
  const at=(r,n)=>n===0?base(r):r.steps[n-1];
  const size=n=>integer(n)&&n<=64*1024*1024;
  const now=r=>r?.ok===true&&r.read_only===true&&r.isolated===true;
  const identity=(a,b)=>['id','created_ms','slot','file','source_sha256','copy_sha256','count','total']
    .every(key=>a[key]===b[key])&&a.layout_revision===b.layout_revision&&layoutKind(a)===layoutKind(b)&&
      !!a.paired===!!b.paired&&['name','sha256','size'].every(k=>
        a.layout?.[k]===b.layout?.[k]&&a.earlier?.[k]===b.earlier?.[k]);
  function valid(r){
    if(!now(r)||!summary(r)||r.loaded_in_game!==false||!hash(r.stamp)||!integer(r.sequence)||
       !integer(r.through)||r.through<r.step||r.through>r.total||!integer(r.actual)||
       (r.pending!==null&&(!integer(r.pending)||r.pending>r.total||r.pending===r.step))||
       (r.actual!==r.step&&r.actual!==r.pending)||r.unchanged!==r.count-(r.layout?0:1)||
       (r.layout?typeof r.layout_path!=='string'||!r.layout_path.endsWith('objects.json'):r.layout_path!==null)||
       ![r.backup,r.working].every(s=>typeof s==='string'&&s.length>0)||r.backup===r.working||
       !Array.isArray(r.steps)||r.steps.length!==r.total||!Array.isArray(r.files)||r.files.length!==r.count)return false;
    const names=new Set(),hashes=new Set([r.source_sha256]);
    for(const f of r.files){
      if(!basename(f?.name)||!hash(f.sha256)||!size(f.size)||(/\.sav$/i.test(f.name)&&f.size<8)||
          (f.name.toLowerCase()==='info'&&!f.size)||names.has(f.name.toLowerCase()))return false;
      names.add(f.name.toLowerCase());
    }
    for(const step of r.steps){
      if(!hash(step?.sha256)||hashes.has(step.sha256)||!size(step.size)||step.size<8||
        typeof step.title!=='string'||!step.title||step.title.length>120)return false;
      hashes.add(step.sha256);
    }
    return names.has('info')&&names.has('game1.sav')&&r.files.find(e=>e.name===r.file)?.sha256===r.source_sha256&&
      at(r,r.total).sha256===r.copy_sha256&&at(r,r.actual).sha256===r.sha256&&at(r,r.actual).size===r.size;
  }
  function verify(r,prior,op){
    const next={next:prior.step+1,redo:prior.step+1,apply:prior.total,undo:prior.step-1,restore:0,recover:prior.step}[op];
    return valid(r)&&identity(r,prior)&&r.stamp!==prior.stamp&&r.sequence===prior.sequence+(op==='recover'?1:2)&&
      r.step===next&&r.through===Math.max(next,prior.through)&&r.pending===null&&
      r.working===prior.working&&r.backup===prior.backup&&r.layout_path===prior.layout_path&&['files','steps'].every(key=>
        r[key].every((v,i)=>['name','title','sha256','size'].every(k=>v[k]===prior[key][i][k])));
  }
  function exported(r,p){
    const kept=r?.whole_slot,original=base(p);
    if(!now(r)||r.id!==p.id||r.stamp!==p.stamp||r.step!==p.step||!hash(r.revision)||
       kept?.slot!==p.slot||kept?.files?.length!==p.count||!Array.isArray(kept.files)||
       !['name','sha256','size'].every(k=>r.earlier?.[k]===p.earlier?.[k]&&
         kept.files.every((v,i)=>v?.[k]===p.files[i][k])))return false;
    const expected={revision:r.revision,bytes:original.size,project:{file:p.file,source_sha256:p.source_sha256,
      copy_sha256:p.sha256,length_delta:p.size-original.size}};
    return window.CTWProjectSlot.checked(r,kept,expected,true);
  }
  // Compare the complete set, including companions. At step zero the
  // untouched working directory and the intended final world are different.
  function directoryRows(p,r){
    const fail=()=>{throw Error('整槽对照与当前步骤、文件或摘要不一致，请重新选择。');};
    if(!now(r)||r.id!==p.id||r.step!==p.step||r.stamp!==p.stamp||r.file!==p.file||
       r.loaded_in_game!==false||typeof r.folder!=='string'||!r.folder||
       !Array.isArray(r.files)||!r.files.length||!Array.isArray(r.other)||r.files.length+r.other.length>512)fail();
    const seen=new Map(),rows=[];
    let total=0;
    for(const f of r.files){
      if(!basename(f?.name)||f.name.length>1024||!hash(f.sha256)||!size(f.size)||
        (total+=f.size)>256*1024*1024||seen.has(f.name.toLowerCase()))fail();
      seen.set(f.name.toLowerCase(),f);
    }
    const unrecognized=new Set();
    for(const s of r.other){
      if(typeof s!=='string'||!s||s.length>1024||basename(s)||/[\\/:\0]/.test(s)||s==='.'||s==='..'||
         unrecognized.has(s.toLowerCase()))fail();
      unrecognized.add(s.toLowerCase());
    }
    const world=seen.get(p.file.toLowerCase());
    if(r.detail===null){
      if(typeof r.reason!=='string'||!r.reason)fail();
    }else if(!world||world.size<8||r.reason!==null||!now(r.detail)||r.detail.id!==p.id||
      r.detail.stamp!==p.stamp||r.detail.step!==p.step||
      (p.layout?r.detail.observation:r.detail.report)?.sha256!==world.sha256)fail();
    let backup=true,goal=true;
    for(const original of p.files){
      const key=original.name.toLowerCase(),file=seen.get(key),target=original.name===p.file;
      seen.delete(key);
      const expected=target&&!p.layout?at(p,p.step||p.total):original;
      const matches=f=>file?.name===original.name&&file.size===f.size&&file.sha256===f.sha256;
      const before=matches(original),after=matches(expected);
      backup=backup&&before;goal=goal&&after;
      const result=!file?'missing':file.name!==original.name?'renamed':before&&after?'same':
        before?'original':after?'goal':'changed';
      rows.push({name:original.name,original,expected,file,result,target});
    }
    for(const file of seen.values())rows.push({name:file.name,file,result:'extra'});
    for(const name of r.other)rows.push({name,result:'unknown'});
    if(seen.size||r.other.length)backup=goal=false;
    if(backup!==r.matches_backup||(p.step?goal:backup)!==r.matches_working||
       (p.layout?null:goal)!==r.matches_goal)fail();
    return rows.sort((a,b)=>Number(!!b.target)-Number(!!a.target)||Number(a.result==='same')-Number(b.result==='same'));
  }
  const message={next:'已应用下一步',redo:'已重做一步',undo:'已撤销一步',apply:'已应用全部步骤',
    restore:'已从整槽备份还原',recover:'已恢复到中断前的步骤'};
  // Escape closes one level at a time, keeping any underlying draft alive.
  window.addEventListener('keydown',e=>{
    if(e.key!=='Escape'&&!(e.ctrlKey&&e.key.toLowerCase()==='k'))return;
    const view=document.querySelector('.ss-away + #save-project');
    if(!view)return;
    e.preventDefault();e.stopImmediatePropagation();
    if(e.key==='Escape')(view.querySelector('#sc-back')||view.querySelector('#ss-back'))?.click();
  },true);
  // The original dialog stays mounted while the user examines the trial.
  // A return restores the exact selection, scroll position and reviewed plan.
  window.CTWTrialFrom=({host,button,current,invoke,origin,copy})=>{
    if(!current()||button.disabled||!button.isConnected||host.inert)return;
    const viewer=document.createElement('section');
    viewer.id='save-project';
    const {slot,file,sha256}=origin.source;
    const kind=origin.selection?.batch?'batch':origin.selection?.template?'template':'copy';
    host.classList.add('ss-away');host.inert=true;host.after(viewer);
    const overlay=host.closest('.dialog-overlay');
    const closing=e=>{
      if(e.target!==overlay&&!e.target.closest('[data-action="close-dialog"]'))return;
      e.preventDefault();e.stopImmediatePropagation();
      viewer.querySelector('#ss-back')?.click();
    };
    overlay?.addEventListener('click',closing,true);
    window.CTWSlotSession({viewer,current:()=>viewer.isConnected&&current(),invoke,origin,
      expected:{slot,file,source_sha256:sha256,copy_sha256:copy,layout:origin.kind==='layout',layout_kind:kind},
      back:()=>{
        overlay?.removeEventListener('click',closing,true);
        viewer.remove();host.inert=false;host.classList.remove('ss-away');button.focus({preventScroll:true});
      }});
  };
  window.CTWSlotSession=({viewer,current,invoke,back,origin,expected})=>{
    viewer.replaceChildren();
    const root=document.createElement('div');
    root.id='ss-panel';viewer.append(root);
    root.innerHTML=`<div class="sp-line sp-head"><strong id="ss-heading">独立副本槽</strong>
       <button class="btn" id="ss-reopen-placement" hidden>复核对象副本…</button>
       <button class="btn" id="ss-list">副本槽列表</button>
       <button class="btn" id="ss-back">返回方案</button></div>
      <div class="help" id="ss-help">操作只更改独立目录中的工作档。原存档和备份不变，未验证游戏载入。</div>
      <div id="ss-pick" hidden><div class="sp-scroll"><table class="v2-table"><thead><tr>
       <th>创建时间</th><th>槽位与世界</th><th>进度</th><th>原档摘要</th><th></th>
      </tr></thead><tbody id="ss-choices"></tbody></table></div></div>
      <div id="ss-review" hidden>
       <div class="sp-line ss-tabs"><button class="btn" id="ss-steps">操作步骤</button><button class="btn" id="ss-files">整槽文件</button>
          <button class="btn soft" id="ss-inspect">核对工作档</button>
          <button class="btn" id="ss-compare">对照单档…</button>
          <button class="btn" id="ss-directory" title="选择单个槽位目录，同时核对目标世界、其他世界、info 和备份">对照整槽…</button>
          <input type="file" id="ss-file" accept=".sav" hidden>
          <span id="ss-count"></span></div>
       <div class="sp-scroll"><table class="v2-table"><thead id="ss-labels"></thead><tbody id="ss-table"></tbody></table></div>
       <div class="sp-line ss-actions">
         <button class="btn" id="ss-refresh">重新核对</button>
         <button class="btn" id="ss-export" hidden>另存整槽</button>
         <button class="btn primary" id="ss-placement" hidden>核对对象副本</button>
         <button class="btn" id="ss-restore">还原整槽</button>
         <button class="btn" id="ss-undo">撤销一步</button>
         <button class="btn soft" id="ss-next">应用下一步</button>
         <button class="btn primary" id="ss-apply">应用全部</button>
         <button class="btn primary" id="ss-recover" hidden>恢复中断前状态</button>
       </div>
       <div class="ss-path"><span id="ss-path-label">工作档</span><code id="ss-working"></code></div>
       <div class="ss-path"><span>原备份</span><code id="ss-backup"></code></div>
      </div>
      <div id="ss-message" class="help" role="status"></div>`;
    const el=k=>root.querySelector('#ss-'+k);
    const active=()=>current()&&root.isConnected&&!viewer.hidden;
    let busy=false,opened=null,files=false,failed=false;
    const note=(s,warn=false)=>{el('message').textContent=s;el('message').classList.toggle('gold',warn);};
    function controls(){
      for(const b of root.querySelectorAll('button'))b.disabled=busy;
      const p=opened;
      el('reopen-placement').hidden=!!p;
      if(!p)return;
      const interrupted=p.pending!==null;
      const missing=p.paired&&!p.earlier;
      el('export').hidden=interrupted||!!p.layout||!!missing;
      el('placement').hidden=interrupted||!p.layout||!p.step||layoutKind(p)==='template';
      el('placement').disabled=busy||failed||el('placement').hidden;
      el('export').disabled=busy||failed||el('export').hidden||!p.step;
      el('export').title=p.step?'保存完整备份和已应用到第 '+p.step+' 步的整槽，未应用的步骤不会带入':'先应用至少一步';
      el('directory').disabled=el('compare').disabled=el('file').disabled=el('inspect').disabled=busy||failed||interrupted||!!missing;
      el('compare').title='选择一份 .sav 文件，对照'+(p.layout?layoutName(p)+'和原有对象':p.step?'已应用的步骤':'完整待应用方案');
      el('inspect').textContent=p.layout?'核对'+(layoutKind(p)==='copy'?'复制落点':layoutName(p)):p.step?'查看已应用项':'对照待应用项';
      el('restore').textContent=p.layout?'还原布局':'还原整槽';
      for(const k of ['undo','restore','apply','next'])el(k).hidden=interrupted;
      el('recover').hidden=!interrupted;
      el('recover').disabled=busy||failed||!interrupted;
      el('undo').disabled=el('restore').disabled=busy||failed||!p.step||interrupted;
      el('next').disabled=el('apply').disabled=busy||failed||p.step>=p.total||interrupted||!!missing;
      el('next').textContent=p.step<p.through?'重做一步':p.layout?'应用到布局':'应用下一步';
      el('apply').hidden=interrupted||p.total-p.step<=1;
    }
    async function execute(msg,fn,canRetry=false){
      if(!active()||root.hidden||busy)return;
      busy=true;controls();note(msg);
      try{await fn();}
      catch(e){if(active()){if(!canRetry)failed=true;note(String(e?.message||e),true);}}
      finally{if(active()){busy=false;controls();}}
    }
    function row(parent,values,tag='td'){
      const tr=document.createElement('tr');
      for(const s of values){
        const cell=document.createElement(tag);
        if(s instanceof Node)cell.append(s);else cell.textContent=s;
        tr.append(cell);
      }
      parent.append(tr);return tr;
    }
    function short(s){
      const v=document.createElement('code');v.textContent=s.slice(0,12)+'…';v.title=s;return v;
    }
    function showLayout(host,p,data,back,file){
      const layout=data?.layout,rows=layout?.rows,kind=layoutKind(p);
      const legacy=kind==='copy'&&layout?.kind===undefined&&p.layout_kind===undefined;
      const skipped=legacy?layout?.skipped??[]:layout?.skipped;
      const positive=n=>integer(n)&&n>0;
      const cell=v=>Array.isArray(v)&&v.length===2&&v.every(integer)&&v[0]<layout.width&&v[1]<layout.height;
      const fail=()=>{throw Error(layoutName(p)+'与当前副本槽、步骤或原始记录不一致。');};
      if(!now(data)||data.id!==p.id||data.step!==p.step||data.stamp!==p.stamp||data.revision!==p.layout_revision||
         data.source_sha256!==p.source_sha256||data.sha256!==p.sha256||!Array.isArray(rows)||!rows.length||
         !Array.isArray(skipped)||rows.length+skipped.length>512||
         !legacy&&(layout.kind!==kind||!hash(layout.reference_sha256))||
         kind!=='template'&&(layout.placement!=null||!legacy&&layout.reference_sha256!==p.source_sha256)||
         kind!=='batch'&&layout.batch!=null||kind==='copy'&&skipped.length||
         ![layout.width,layout.height,layout.fixed].every(positive)||layout.width*layout.height>200000||
         ![layout.total,layout.shared,layout.linked,layout.quests,layout.residents].every(integer)||
         layout.total<layout.fixed||layout.total+rows.length>20000||layout.linked>rows.length)fail();
      const used=new Set(),serials=new Map(),records=new Map(),planned=new Set();
      let previous=-1,delta,description='';
      if(kind==='batch'){
        const b=layout.batch;
        if(typeof b?.id!=='string'||!b.id||!positive(b.count)||b.count>16||b.count!==rows.length+skipped.length||
           !positive(b.spacing)||b.spacing>12||![b.col,b.row].every(n=>Number.isSafeInteger(n)&&Math.abs(n)<=1000))fail();
        const cols=Math.ceil(Math.sqrt(b.count));
        for(let i=0;i<b.count;i++)planned.add(String([b.col+i%cols*b.spacing,b.row+Math.floor(i/cols)*b.spacing]));
        description=b.id+' · 起点 ('+b.col+', '+b.row+') · 间距 '+b.spacing+' 格 · 计划 '+b.count+' 个。';
      }else if(kind==='template'){
        const v=layout.placement;
        if(typeof v?.file!=='string'||!v.file.endsWith('.map')||v.file.length>255||/[\\/:]/.test(v.file)||
           !hash(v.template_sha256)||!integer(v.start)||!cell([v.left,v.top])||!['front','inner','both'].includes(v.scope)||
           v.variant!==null&&(!positive(v.variant)||v.variant>24)||layout.reference_sha256===p.source_sha256)fail();
        description=v.file+(v.variant?' #'+v.variant:'')+' · '+({front:'前景',inner:'内层',both:'双层'})[v.scope]+
          ' · 左上角 ('+v.left+', '+v.top+') · 仅核对本次预览，未应用地图图层。';
      }
      const take=(id,to)=>{
        if(kind==='batch'&&(id!==layout.batch.id||!planned.delete(String(to))))fail();
      };
      for(const v of rows){
        const t=v?.position;
        if(!positive(t?.serial)||t.serial>=4294967295||!integer(v.record)||v.record>=layout.fixed||
           typeof v.name!=='string'||typeof v.id!=='string'||!v.id||!cell(v.from)||!cell(v.to)||used.has(String(v.to))||
           t.col!==v.to[0]||t.row!==v.to[1]||
           ![t.other_anchors,t.same_batch,t.front].every(integer)||typeof t.clipped!=='boolean')fail();
        const prior=records.get(v.record);
        if(prior&&(prior.position.serial!==t.serial||prior.id!==v.id||String(prior.from)!==String(v.from))||
           serials.has(t.serial)&&serials.get(t.serial)!==v.record)fail();
        if(kind==='copy'){
          delta??=v.to.map((n,i)=>n-v.from[i]);
          if(v.record<=previous||v.to.some((n,i)=>n-v.from[i]!==delta[i]))fail();
          previous=v.record;
        }
        take(v.id,v.to);
        used.add(String(v.to));serials.set(t.serial,v.record);records.set(v.record,v);
      }
      for(const v of skipped){
        if(typeof v?.id!=='string'||!v.id||![v.col,v.row].every(Number.isSafeInteger)||!integer(v.existing)||!integer(v.examples)||
           typeof v.reason!=='string'||!v.reason||v.reason.length>80||used.has(String([v.col,v.row]))||
           (cell([v.col,v.row])?v.reason==='越界':v.reason!=='越界'))fail();
        take(v.id,[v.col,v.row]);
      }
      if(planned.size||kind==='batch'&&records.size!==1||records.size+layout.shared>layout.fixed)fail();
      if(file)return window.CTWObjectArchive.layout(host,layout,data.observation,file,back,layoutName(p));
      host.innerHTML='<div class="sp-line sp-head"><strong></strong><button class="btn" id="sc-back">返回副本槽</button></div>'+
        '<p class="help"></p><div class="sp-scroll"><table class="v2-table"><thead><tr><th>原序号</th><th>对象</th><th>原位置</th><th>目标</th><th>显示框提示</th></tr></thead><tbody></tbody></table></div>'+
        '<div class="help">新落点只保存在布局文件中。显示框用于提示重叠，不能据此确认占地和关联效果。</div>';
      host.querySelector('strong').textContent=layoutName(p)+' · '+p.file+' · '+(p.step?'已加入布局':'待加入布局')+' '+rows.length+' 个落点'+
        (kind==='copy'?'':' · 跳过 '+skipped.length);
      host.querySelector('p').textContent=description+'原有 '+layout.total+' 条记录全部保留，含未选同格 '+layout.shared+' 条。'+
        '布局固定锚点 '+layout.fixed+' → '+(layout.fixed+rows.length*p.step)+'，来源含关联字段 '+layout.linked+' 条。';
      for(const v of rows){
        const t=v.position;
        const warnings=[t.clipped?'越界':'',t.front?'含前景 '+t.front:'',t.other_anchors?'原锚点 '+t.other_anchors:'',
          t.same_batch?'同批相交 '+t.same_batch:''].filter(Boolean).join(' · ');
        const tr=row(host.querySelector('tbody'),['#'+t.serial,v.name||v.id,v.from.join(', '),v.to.join(', '),warnings||'未见重叠']);
        tr.dataset.layoutRecord=String(v.record);
      }
      for(const v of skipped){
        const title=rows.find(r=>r.id===v.id)?.name||v.id;
        const tr=row(host.querySelector('tbody'),['跳过',title,'—',v.col+', '+v.row,v.reason]);
        tr.dataset.layoutSkipped=v.reason;
        tr.title='已有对象 '+v.existing+' 个 · 同类固定样本 '+v.examples+' 个';
      }
      host.querySelector('#sc-back').onclick=back;
    }
    function render(){
      const p=opened;
      el('pick').hidden=true;el('review').hidden=false;el('list').hidden=false;
      el('list').textContent='副本槽列表';
      el('heading').textContent=(p.layout?layoutName(p):'独立副本槽')+' · '+p.slot+' / '+p.file;
      el('help').textContent=p.layout?(layoutKind(p)==='template'?'只保留本次模板的对象落点，未应用地图图层。':'')+
        '布局仅写入 objects.json，原档和工作档不变。'+(layoutKind(p)==='template'?'':'应用后可核对单格对象，另存为世界副本。'):'操作只更改独立目录中的工作档。原存档和备份不变，未验证游戏载入。';
      if(p.paired)el('help').textContent=p.earlier?'已保留结构对照的两份来源。只处理核对过的图层和手选记录，未确认完整归属。':
        '旧副本槽缺少较早存档，仍可撤销或还原。要继续核对，请从原来的双来源副本重新建槽。';
      el('count').textContent='第 '+p.step+' / '+p.total+' 步 · '+p.unchanged+' 份其他文件不变';
      el('steps').setAttribute('aria-pressed',String(!files));
      el('files').setAttribute('aria-pressed',String(files));
      const h=el('labels'),body=el('table');h.replaceChildren();body.replaceChildren();
      if(files){
        row(h,['文件','原始字节','备份摘要','工作档摘要','核对结果'],'th');
        if(p.earlier)row(body,['较早的 '+p.earlier.name,p.earlier.size.toLocaleString(),short(p.earlier.sha256),'—','仅供对照']);
        for(const e of p.layout?[p.layout,...p.files]:p.files){
          const target=e===base(p);
          const tr=row(body,[e.name,e.size.toLocaleString(),short(e.sha256),short(target?p.sha256:e.sha256),
            target?(p.actual?'按步骤变化':'原始内容'):'相同']);
          if(target)tr.dataset.focus='true';
        }
      }else{
        row(h,['步骤','内容','字节数','文件摘要','当前状态'],'th');
        for(let i=0;i<=p.total;i++){
          const s=at(p,i);
          const state=i===p.actual?(p.pending===null?'当前位置':'中断时内容'):i<p.actual?'已应用':i<=p.through?'可重做':'待应用';
          const tr=row(body,[i,i?s.title:p.layout?'原始布局':'完整备份',s.size.toLocaleString(),short(s.sha256),state]);
          if(i===p.actual)tr.dataset.focus='true';
        }
      }
      el('path-label').textContent=p.layout?'布局文件':'工作档';
      el('working').textContent=p.layout_path||p.working;el('backup').textContent=p.backup;
      el('table').closest('.sp-scroll').scrollTop=0;
    }
    function show(r,text){
      failed=false;opened=r;render();
      if(r.pending!==null)note('上次从第 '+r.step+' 步切换到第 '+r.pending+' 步时中断。核对后可恢复第 '+r.step+' 步。',true);
      else note(text+'。共核对 '+(r.count+Number(!!r.layout))+' 份文件，'+(r.layout?'布局':'工作档')+'与第 '+r.step+' 步逐字节一致。');
    }
    const read=entry=>execute('正在核对整槽备份、工作档和操作记录…',async()=>{
      const r=await invoke('open_slot_session',{id:entry.id});
      if(!active())return;
      if(!valid(r)||!identity(r,entry))throw Error(r?.error||'副本槽与列表不一致，请刷新。');
      show(r,'已重新打开');
    });
    const list=()=>execute('正在查找本程序创建的副本槽…',async()=>{
      opened=null;files=false;
      el('help').textContent='世界副本与对象布局分开保存。原存档、游戏目录和备份不变。';
      el('heading').textContent='独立副本槽';el('review').hidden=el('pick').hidden=true;
      const r=await invoke('list_slot_sessions');
      if(!active())return;
      if(!now(r)||!integer(r.skipped)||!Array.isArray(r.rows)||!r.rows.every(o=>summary(o)&&typeof o.interrupted==='boolean')||
          new Set(r.rows.map(o=>o.id)).size!==r.rows.length)throw Error(r?.error||'副本槽列表不完整。');
      el('list').textContent='刷新列表';
      const body=el('choices');body.replaceChildren();
      for(const entry of r.rows){
        const b=document.createElement('button');b.type='button';b.className='btn soft';
        b.textContent='核对并打开';b.dataset.session=entry.id;b.onclick=()=>read(entry);
        row(body,[new Date(entry.created_ms).toLocaleString('zh-CN',{hour12:false}),entry.slot+' / '+entry.file+(entry.layout?' · '+layoutName(entry):entry.paired?' · 双来源':''),
          entry.interrupted?'有中断':entry.step+' / '+entry.total,short(entry.source_sha256),b]);
      }
      el('pick').hidden=!r.rows.length;
      note((r.rows.length?'共 '+r.rows.length+' 个副本槽。打开后逐份核对。':'尚无副本槽。在整合副本中核对差异后可新建，也可在整槽文件页新建。')+
        (r.skipped?' '+r.skipped+' 个目录的记录异常，已跳过。':''),!!r.skipped);
    });
    function act(op){
      const prior=opened;
      if(failed||!prior||!Object.hasOwn(message,op)||el(op==='redo'?'next':op).disabled)return;
      execute('正在核对上一步、切换工作档并复读…',async()=>{
        const r=await invoke('change_slot_session',{id:prior.id,stamp:prior.stamp,action:op});
        if(!active()||opened!==prior)return;
        if(!verify(r,prior,op))throw Error(r?.error||'返回的步骤或摘要与请求不一致，请重新核对。');
        show(r,r.layout&&op==='restore'?'已还原布局':message[op]);
      });
    }
    el('back').onclick=()=>{if(!busy&&active())back();};
    el('list').onclick=list;
    function placement(reopen){
      const prior=opened,button=el(reopen?'reopen-placement':'placement');
      if(button.hidden||button.disabled||reopen===!!prior)return;
      execute(reopen?'正在读取原件和对象副本…':'正在核对来源、落点、两处编号与整档回退…',async()=>{
        const result=reopen?await invoke('open_saved_placement'):await invoke('preview_slot_placement',{id:prior.id,stamp:prior.stamp});
        if(!active()||opened!==prior)return;
        if(reopen&&result?.cancelled){note('已取消选择。');return;}
        window.CTWSlotPlacement({root,button,prior,result,invoke,row,active:()=>active()&&opened===prior});
        note(reopen?'已从保留原件复算对象副本。':'布局与副本槽内的世界文件均未改变。');
      },true);
    }
    el('placement').onclick=()=>placement(false);
    el('reopen-placement').onclick=()=>placement(true);
    el('refresh').onclick=()=>read(opened);
    el('export').onclick=()=>{
      const prior=opened;
      if(!prior||failed||el('export').disabled||el('export').hidden)return;
      execute('正在重算已应用步骤，核对整槽备份与工作档…',async()=>{
        const r=await invoke('export_slot_session',{id:prior.id,stamp:prior.stamp});
        if(!active()||opened!==prior)return;
        if(!exported(r,prior))throw Error(r?.error||'另存结果与当前步骤或文件不一致，请重新核对。');
        note('');
        const line=document.createElement('div'),path=document.createElement('code'),copy=document.createElement('button');
        line.className='ss-path';
        path.id='ss-saved';path.textContent=path.title=r.path;
        copy.className='btn';copy.textContent='复制路径';copy.type='button';
        copy.onclick=async()=>{
          try{await navigator.clipboard.writeText(r.path);copy.textContent='已复制';}
          catch{
            const range=document.createRange(),selection=window.getSelection();
            range.selectNodeContents(path);selection.removeAllRanges();selection.addRange(range);
            copy.textContent='按 Ctrl+C';
          }
        };
        line.append('已另存至第 '+prior.step+' 步',path,copy);
        el('message').append(line);
      });
    };
    function showDirectory(p,r){
      const rows=directoryRows(p,r),host=document.createElement('section');
      host.className='ss-compare ss-directory';
      host.innerHTML=`<div class="sp-line sp-head"><strong></strong>
          <button class="btn soft" id="sd-detail">逐项对照世界</button>
          <button class="btn" id="sc-back">返回副本槽</button></div>
        <code id="sd-path"></code><div id="sd-summary" role="status"></div>
        <div class="sp-scroll"><table class="v2-table" id="sd-table"><thead></thead><tbody></tbody></table></div>
        <div class="help" id="sd-note"></div>`;
      const find=s=>host.querySelector(s),button=find('#sd-detail'),back=find('#sc-back');
      const title=p.step?'第 '+p.step+' 步':'全部待应用项';
      const states={missing:'缺失',renamed:'名称有异',same:'一致',original:'仍为原档',goal:'符合目标',
        changed:'内容有异',extra:'多出',unknown:'其他文件，未读取'};
      const paths=find('#sd-path');
      paths.textContent=paths.title=r.folder;
      const counts=key=>rows.filter(v=>v.result===key).length;
      const extra=counts('extra')+counts('unknown'),different=counts('changed')+counts('renamed');
      find('strong').textContent='整槽对照 · '+p.file+' · '+(p.layout?layoutName(p):title);
      const summary=find('#sd-summary');
      summary.textContent=(r.matches_backup?'整槽与原备份一致':r.matches_goal?'整槽与'+title+'一致':
        '整槽存在差异')+'　原有 '+p.files.length+' 份 · 选中 '+(r.files.length+r.other.length)+' 份'+
        ' · 有异 '+different+' · 缺失 '+counts('missing')+' · 多出 '+extra;
      summary.classList.toggle('gold',!r.matches_backup&&!r.matches_goal);
      row(find('thead'),['文件','原备份',...(p.layout?[]:[p.step?'第 '+p.step+' 步':'完整目标']),'所选目录','结果'],'th');
      const cell=f=>{
        if(!f)return '—';
        const digest=short(f.sha256);
        digest.title=f.size.toLocaleString()+' 字节 · '+f.sha256;
        return digest;
      };
      for(const v of rows){
        const item=row(find('tbody'),[v.name+(v.result==='renamed'?' → '+v.file.name:''),cell(v.original),
          ...(p.layout?[]:[cell(v.expected)]),cell(v.file),states[v.result]]);
        item.dataset.comparison=v.result;
        if(v.target)item.dataset.world='true';
      }
      const hint=find('#sd-note');
      hint.textContent=(r.reason?r.reason+'。':'')+(p.layout?'布局不改变槽位文件。请另查对象落点。':
        !p.step?'第 0 步的工作档仍是原备份。目标列显示全部待应用项。':'')+
        '按文件名、大小和 SHA-256 核对。请确认目录来源，未验证游戏载入或云同步。';
      if(r.reason)hint.classList.add('gold');
      back.onclick=()=>{host.remove();root.hidden=false;el('directory').focus();};
      if(!r.detail)button.hidden=true;
      else{
        const detail=document.createElement('div');
        detail.className='ss-compare';
        const inspect=p.layout?showLayout:window.CTWSaveComparison.session;
        inspect(detail,p,r.detail,()=>{
          detail.replaceWith(host);button.focus();
        },rows.find(x=>x.target).file);
        const backToFiles=detail.querySelector('#sc-back');
        backToFiles.textContent='返回整槽对照';
        button.textContent=p.layout?'核对对象落点':'逐项对照世界';
        button.onclick=()=>{host.replaceWith(detail);backToFiles.focus();};
      }
      root.hidden=true;root.after(host);
      (button.hidden?back:button).focus();
    }
    el('directory').onclick=()=>execute('请选择包含 info 和世界文件的槽位目录…',async()=>{
      const prior=opened;
      const r=await invoke('compare_session_directory',{id:prior.id,stamp:prior.stamp});
      if(!active()||opened!==prior||root.hidden)return;
      if(r?.cancelled===true&&r.ok===false&&r.read_only===true){note('已取消选择，副本槽未改变。');return;}
      if(!r?.ok)throw Error(r?.error||'无法对照所选槽位。');
      showDirectory(prior,r);
      note('已对照所选目录，副本槽仍在第 '+prior.step+' 步。');
    },true);
    const review=file=>execute(file?'正在核对所选存档和副本槽方案…':'正在逐项对照整槽备份与工作档…',async()=>{
      const prior=opened;
      const here=()=>active()&&opened===prior&&!root.hidden;
      const fields={id:prior.id,stamp:prior.stamp};
      const packet=file?await window.CTWSaveComparison.attachment(file,fields,here):null;
      if(!here())return;
      const data=file?await invoke('compare_slot_session',packet.payload):await invoke('inspect_slot_session',fields);
      if(!here())return;
      if(!data?.ok)throw Error(data?.error||'无法核对所选文件。');
      const detail=document.createElement('div');
      detail.className='ss-compare';
      const inspect=prior.layout?showLayout:window.CTWSaveComparison.session;
      inspect(detail,prior,data,()=>{
        detail.remove();root.hidden=false;el(file?'compare':'inspect').focus();
      },packet);
      root.hidden=true;root.after(detail);
      note(file?'已对照 '+file.name+'。第 '+prior.step+' 步及工作档均未改变。':(prior.layout?'布局':'工作档')+'与第 '+prior.step+' 步一致。');
      detail.querySelector('#sc-back').focus();
    },!!file);
    el('inspect').onclick=()=>review(null);
    el('compare').onclick=()=>el('file').click();
    el('file').onchange=()=>{
      const f=el('file').files?.[0];el('file').value='';
      if(f&&opened&&!el('compare').disabled)review(f);
    };
    el('steps').onclick=()=>{files=false;render();};
    el('files').onclick=()=>{files=true;render();};
    for(const op of ['restore','apply','undo','recover'])el(op).onclick=()=>act(op);
    el('next').onclick=()=>act(opened.step<opened.through?'redo':'next');
    if(!origin){list();return;}
    execute('正在另建完整备份、重算每一步并核对工作档…',async()=>{
      const r=await invoke('create_slot_session',{origin});
      if(!active())return;
      if(!valid(r)||r.pending!==null||r.step!==0||r.through!==0||r.sequence!==0||
          r.file!==expected.file||r.slot!==expected.slot||r.source_sha256!==expected.source_sha256||!!r.layout!==!!expected.layout||
          (expected.layout?r.layout_revision!==origin.revision||layoutKind(r)!==expected.layout_kind:r.copy_sha256!==expected.copy_sha256)||
          expected.files&&(r.files.length!==expected.files.length||r.files.some((f,i)=>['name','size','sha256'].some(k=>f[k]!==expected.files[i][k]))))
        throw Error(r?.error||'新副本槽与选定的方案不符，请返回核对。');
      show(r,'已保存完整备份，尚未应用方案');
    });
  };
})();
