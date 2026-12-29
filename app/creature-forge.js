// Creature forge. Only an explicit selection is submitted. The backend owns
// the lifetime and recovery of effects, including when navigating elsewhere.
window.CTWCreatureForge=function({invoke,dialog,icon,escape:esc,toast,mapPalette,mapViewport,connection,writable,refresh,afterChange,openPage}){
  const SIZE=50,localKey='ctw.creature-forge.presets.v1';
  const kinds={animal:'动物',monster:'怪物',water:'水生',resident:'居民',pet:'宠物',other:'其他'};
  const normal=()=>({scale:'2',relative:false,max:'',hp:'',fill:false,minutes:'1',seconds:'0',manual:false});
  const num=v=>Number.isFinite(v)?String(Number(v.toFixed(3))):'—';
  const mult=v=>Number.isFinite(v)?num(v)+'×':'—';
  const clock=n=>Math.floor(n/60)+' 分 '+String(n%60).padStart(2,'0')+' 秒';
  const duration=s=>s?(s<60?s+' 秒':(s%60?clock(s):(s/60)+' 分钟')):'手动停止';
  const msg=e=>String(e?.message||e||'请刷新后重试。');
  const same=(a,b)=>!!a&&!!b&&a.pid===b.pid&&!!a.world_session&&a.world_session===b.world_session;
  const ready=(s)=>writable()&&same(s,connection())&&s?.build===27594712;
  const int=(n,min,max)=>Number.isInteger(n)&&n>=min&&n<=max;
  const point=(r,m)=>int(r?.col,0,m.width-1)&&int(r?.row,0,m.height-1);
  const matches=(r,a)=>!a||(Math.abs(r.col-a.x)<=a.radius&&Math.abs(r.row-a.y)<=a.radius);
  const keyOK=k=>typeof k==='string'&&/^[0-9a-f]{64}$/.test(k);
  const q=name=>host?.querySelector('#cf-'+name);
  const top=name=>document.getElementById(name);
  const active=()=>host?.isConnected;
  let host=null,source=null,carry=null,request=0,session='',busy=false,fetching=false;
  let search='',kind='',scope=null,page=0,onlyPicked=false,form=normal(),note='',bad=false;
  let picked=new Set(),review=null,reviewNode=null,model=null,camera=null,mapRoot=null,mapRequest=0;
  let task=null,pollTimer=0,pollRevision=0,taskError='',pendingStart=false;
  let activeKeys=new Set(),trackingOnly=false,readDue=false;
  function scheduleStats(){
    if(!active())return;
    readDue=true;
    queueMicrotask(refreshDue);
  }
  function refreshDue(){
    if(!active()||!readDue||busy||pendingStart||fetching||reviewNode?.isConnected||mapRoot?.isConnected)return;
    readDue=false;
    update(true);
  }
  const initial=()=>`
    <section class="panel cf-list" aria-label="本局生物">
      <div class="cf-tools">
        <label class="searchbox">${icon('search')}<input id="cf-search" type="search" placeholder="名称、物种 ID 或 #编号" aria-label="查找改造生物"></label>
        <select id="cf-kind" aria-label="筛选生物类别">
          <option value="">全部类别</option>
        </select>
        <button class="btn small" type="button" id="cf-picked" aria-pressed="false">只看已选</button>
      </div>
      <div class="cf-info">
        <span id="cf-result">正在读取…</span>
        <button class="textbtn" id="cf-scope" hidden></button>
        <button class="textbtn" id="cf-track" hidden aria-pressed="false">只看改造中</button>
        <span class="spacer"></span>
        <button class="textbtn" id="cf-match" disabled>勾选全部结果</button>
      </div>
      <div class="cf-table" id="cf-scroll">
        <table><thead><tr><th><input type="checkbox" id="cf-all" aria-label="勾选本页可改造的生物" title="勾选本页" disabled></th>
          <th>名称 / 编号</th><th>生命 / 上限</th><th>体型</th><th>地图格</th>
        </tr></thead><tbody id="cf-body"></tbody></table>
        <div id="cf-empty-list" role="status" class="cf-empty">正在读取本局生物…</div>
      </div>
      <div class="cf-pager">
        <b id="cf-count">已选 0 只</b><button type="button" class="textbtn" id="cf-clear" disabled>清空</button>
        <span class="spacer"></span><span class="cf-pagesize">每页 50 只</span>
        <button class="btn small" id="cf-prev" disabled>上页</button>
        <span id="cf-page" class="mono">1 / 1</span>
        <button class="btn small" id="cf-next" disabled>下页</button>
      </div>
    </section>
    <section class="panel cf-side" aria-label="改造设置">
      <div class="cf-head"><h3>${icon('sliders')} 改造设置</h3><button class="textbtn" id="cf-reset">重置参数</button></div>
      <div class="cf-config">
        <fieldset id="cf-form">
          <div class="cf-presets"><select id="cf-preset" aria-label="选择改造方案"></select>
            <button type="button" class="btn small soft" id="cf-save">${icon('star')} 保存方案</button>
            <button class="textbtn" type="button" id="cf-remove" hidden>移除</button>
          </div>
          <div class="cf-group">
            <div class="cf-label"><b>体型倍率</b><span id="cf-mode-hint">留空保持原样</span></div>
            <div class="cf-pair"><select id="cf-relative" aria-label="体型计算方式"><option value="no">指定倍率</option><option value="yes">按原体型</option></select>
              <label class="cf-unit"><input type="number" aria-label="体型倍率" id="cf-scale" min="0.05" max="20" step="0.05" placeholder="不改"><span>×</span></label>
            </div>
            <div class="cf-sizes">${['0.3','1','2','4',''].map(s=>`<button type="button" data-cf-size="${s}" aria-pressed="false">${s?s+'×':'不改'}</button>`).join('')}</div>
          </div>
          <div class="cf-group">
            <div class="cf-label"><b>生命属性</b><label class="cf-check"><input type="checkbox" id="cf-fill">按上限补满</label></div>
            <div class="cf-pair">
              <label>当前生命<input type="number" id="cf-hp" placeholder="不改" min="0.1" max="1000000" step="0.1"></label>
              <label>生命上限<input type="number" id="cf-max" placeholder="不改" min="0.1" max="1000000" step="0.1"></label>
            </div>
          </div>
          <div class="cf-group">
            <div class="cf-label"><b>持续时间</b><label class="cf-check"><input type="checkbox" id="cf-manual">直到手动停止</label></div>
            <div class="cf-pair" id="cf-timer">
              <label class="cf-unit"><input id="cf-minutes" aria-label="持续分钟" type="number" min="0" max="1440" step="1"><span>分</span></label>
              <label class="cf-unit"><input id="cf-seconds" aria-label="持续秒数" type="number" min="0" max="59" step="1"><span>秒</span></label>
            </div>
            <p class="cf-tip" id="cf-hold">按实际时间计时。到期或停止时恢复原属性。</p>
          </div>
        </fieldset>
      </div>
      <div class="cf-end">
        <div class="cf-task" id="cf-task" hidden>
          <div><b id="cf-phase"></b><strong class="mono" id="cf-remaining"></strong></div>
          <span id="cf-outcome"></span>
        </div>
        <div class="cf-limits" id="cf-limits" hidden><button type="button" class="textbtn" id="cf-drop-limited">移出仅生命个体</button>
          <button type="button" class="textbtn" id="cf-heal-only">改为仅调生命</button></div>
        <div id="cf-note" role="status"></div>
        <button type="button" id="cf-preview" class="btn primary full" disabled>${icon('eye')} 预览改造</button>
        <button type="button" id="cf-stop" class="btn primary full" hidden>停止并恢复</button>
      </div>
    </section>`;
  function validList(r){
    if(r?.ok!==true||r.read_only!==true||!ready(r)||!int(r.width,1,10000)||!int(r.height,1,10000)
        ||!Array.isArray(r.rows)||r.rows.length>40000)return false;
    const keys=new Set(),ids=new Set();
    for(const a of r.rows){
      if(!a||typeof a.id!=='string'||!a.id||typeof a.key!=='string'||!a.name||
        !int(a.serial,1,4294967294)||ids.has(a.serial)||keys.has(a.key)||!point(a,r)||
        !Number.isFinite(a.hp)||a.hp<=0||typeof a.editable!=='boolean')return false;
      if(a.editable&&(!keyOK(a.key)||(!a.health_only&&(!Number.isFinite(a.scale)||a.scale<=0))||
        !Number.isFinite(a.max_hp)||a.max_hp<a.hp-0.001))return false;
      keys.add(a.key);ids.add(a.serial);
    }
    return true;
  }
  function take(s,rows){
    carry={pid:s.pid,world_session:s.world_session,
      members:rows.map(r=>({id:r.species_id||r.id,serial:r.serial}))};
  }
  function populate(s){
    const keep=same(source,s);
    if(!keep){picked.clear();scope=null;model=null;page=0;onlyPicked=false}
    source=s;
    const pending=carry;carry=null;
    const available=new Set(s.rows.filter(r=>r.editable).map(r=>r.key));
    const old=picked.size;
    for(const key of picked)if(!available.has(key))picked.delete(key);
    if(pending){
      if(!same(s,pending)){notice('存档已切换，未带入原名单的勾选项。',true)}
      else{
        const present=new Map(pending.members.map(a=>[a.serial,a.id]));
        for(const r of s.rows)if(r.editable&&present.get(r.serial)===r.id)picked.add(r.key);
        onlyPicked=picked.size>0;
        const missed=pending.members.length-picked.size;
        notice(missed?'已带入 '+picked.size+' 只，另有 '+missed+' 只已离场或不支持改造。':'已带入 '+picked.size+' 只勾选的生物。',missed>0);
      }
    }else if(old>picked.size)notice('已移除 '+(old-picked.size)+' 只离场或身份变化的生物。',true);
    if(!picked.size)onlyPicked=false;
    const types=[...new Set(s.rows.map(r=>r.kind))];
    if(!types.includes(kind))kind='';
    q('kind').innerHTML='<option value="">全部类别</option>'+types.map(k=>`<option value="${esc(k)}">${esc(kinds[k]||'其他')}</option>`).join('');
    q('kind').value=kind;
  }
  const currentRows=()=>source?.rows||[];
  const selected=()=>currentRows().filter(r=>picked.has(r.key)&&r.editable);
  function filtered(area=scope,ignorePicked=false){
    const term=search.toLowerCase().trim().replace('，',',').replace(/\s/g,'');
    return currentRows().filter(r=> (!trackingOnly||activeKeys.has(r.key))&&(!kind||kind===r.kind)&&matches(r,area)&&
      (ignorePicked||!onlyPicked||picked.has(r.key))&&(!term||
       [r.name,r.id,'#'+r.serial,r.col+','+r.row].join('|').toLowerCase().replace(/\s/g,'').includes(term)));
  }
  const onPage=rows=>rows.slice(page*SIZE,(page+1)*SIZE);
  function paintList(reset=false){
    if(!active())return;
    const rows=filtered(),pages=Math.max(1,Math.ceil(rows.length/SIZE));
    page=Math.max(0,Math.min(page,pages-1));
    const part=onPage(rows);
    const supported=rows.filter(r=>r.editable).length;
    q('result').textContent=source?`匹配 ${rows.length} 只 · 可改 ${supported} 只`:'暂未读取';
    q('track').hidden=!task?.running||!same(task,source)||!activeKeys.size;
    q('track').setAttribute('aria-pressed',String(trackingOnly));
    q('track').textContent=trackingOnly?'显示全部':'只看改造中';
    q('scope').hidden=!scope;
    if(scope)q('scope').textContent=`(${scope.x}, ${scope.y}) ± ${scope.radius} 格 ×`;
    q('page').textContent=(page+1)+' / '+pages;
    q('prev').disabled=!page;q('next').disabled=page>=pages-1;
    q('empty-list').hidden=part.length>0;
    q('empty-list').textContent=source?(scope?'范围内没有符合条件的生物。':'没有匹配的生物，请更换筛选条件。'):
      fetching?'正在读取本局生物…':note||'请先进入存档地图。';
    q('body').innerHTML=part.map((r,i)=>{
      const locked=!r.editable, mark=picked.has(r.key);
      const reason=locked?esc(r.reason||'无法确认生物属性。'):r.health_only?'仅支持当前生命或按上限补满。':'';
      return `<tr data-cf-index="${i}" data-selected="${mark}" class="${locked?'cf-readonly':''}" title="${reason||esc(r.name+' · '+r.id)}">
        <td><input type="checkbox" aria-label="勾选 ${esc(r.name)} #${r.serial}" data-cf-check ${mark?'checked':''} ${locked?'disabled':''}></td>
        <td><div class="cf-name"><b>${esc(r.name)}</b><small>${esc(kinds[r.kind]||'其他')} · #${r.serial}${activeKeys.has(r.key)?'<em>改造中</em>':''}</small></div></td>
        <td><span class="mono">${num(r.hp)}<small> / ${num(r.max_hp)}</small></span>
        ${locked?'<small class="cf-read-label">仅查看</small>':`<span class="cf-health"><i style="width:${Math.min(100,100*r.hp/r.max_hp)}%"></i></span>`}</td>
        <td class="mono">${r.health_only?'<span class="cf-read-label">仅生命</span>':mult(r.scale)}</td>
        <td><button class="textbtn mono" aria-label="地图定位 #${r.serial}" data-cf-locate>${icon('target')}${r.col}, ${r.row}</button></td></tr>`;
    }).join('');
    if(reset)q('scroll').scrollTop=0;
    paintSelection(rows);
  }
  function paintSelection(rows=filtered()){
    const visible=onPage(rows),can=visible.filter(r=>r.editable),n=can.filter(r=>picked.has(r.key)).length;
    const full=q('all');
    full.disabled=!can.length||fetching;
    full.checked=!!n&&n===can.length;
    full.indeterminate=n>0&&n<can.length;
    q('match').disabled=fetching||!rows.some(r=>r.editable&&!picked.has(r.key));
    q('clear').disabled=!picked.size;
    q('picked').disabled=!picked.size&&!onlyPicked;
    q('picked').setAttribute('aria-pressed',String(onlyPicked));
    q('count').textContent='已选 '+picked.size+' 只';
    for(const row of q('body').children){
      const sel=picked.has(visible[Number(row.dataset.cfIndex)]?.key);
      row.dataset.selected=String(sel);row.querySelector('input').checked=sel;
    }
    paintForm();
  }
  function notice(text='',error=false){
    note=text;bad=error;
    if(active())paintForm();
  }


  const templates=[
    ['袖珍生物 · 0.3×',{...normal(),scale:'0.3'}],
    ['区域巨化 · 3×',{...normal(),scale:'3'}],
    ['泰坦巨兽 · 4× / 200 生命',{...normal(),scale:'4',max:'200',fill:true}],
    ['保持满血 · 原体型',{...normal(),scale:'',fill:true}]
  ];
  function params(f,fromUI=false){
    function read(key,title,min,max,integer=false,optional=true){
      if(fromUI&&q(key).validity.badInput)throw Error('请填入有效的'+title+'。');
      const raw=f[key];
      if(optional&&raw==='')return null;
      const v=Number(raw);
      if(raw===''||typeof raw!=='string'||!Number.isFinite(v)||v<min||v>max||(integer&&!Number.isInteger(v)))
        throw Error(`${title}范围为 ${min}–${max}${integer?'，请填整数':''}。`);
      return v;
    }
    const scale=read('scale','体型倍率',.05,20);
    const hp=f.fill?null:read('hp','生命',.1,1000000),max_hp=read('max','生命上限',.1,1000000);
    if(hp===null&&max_hp===null&&scale===null&&!f.fill)throw Error('请至少设置一项属性。');
    if(hp!==null&&max_hp!==null&&hp>max_hp)throw Error('当前生命不能高于新上限。');
    const seconds=f.manual?0:read('minutes','分钟',0,1440,true,false)*60+read('seconds','秒数',0,59,true,false);
    if(!f.manual&&(!seconds||seconds>86400))throw Error('定时时长应在 1 秒到 24 小时之间。');
    return {scale,relative:scale!==null&&f.relative,hp,max_hp,fill:f.fill,seconds};
  }
  function readPresets(){
    try{
      const saved=JSON.parse(localStorage.getItem(localKey)||'[]');
      if(!Array.isArray(saved))return [];
      return saved.filter(s=>{
        if(typeof s?.name!=='string'||!s.name.trim()||s.name.length>32||!s.form)return false;
        if(Object.entries(normal()).some(([k,v])=>typeof s.form[k]!==typeof v))return false;
        try{params(s.form);return true}catch{return false}
      }).map(s=>({name:s.name,form:Object.fromEntries(Object.keys(normal()).map(k=>[k,s.form[k]]))}));
    }catch{return []}
  }
  let saved=readPresets();
  function presets(value=''){
    const current=q('preset');
    current.innerHTML='<option value="">选择常用方案</option><optgroup label="预设">'+
      templates.map(([name],i)=>`<option value="b${i}">${esc(name)}</option>`).join('')+'</optgroup>'+
      (saved.length?'<optgroup label="我的方案">'+saved.map((s,i)=>`<option value="s${i}">${esc(s.name)}</option>`).join('')+'</optgroup>':'');
    current.value=value;q('remove').hidden=!value.startsWith('s');
  }
  function storePresets(next,id){
    try{
      localStorage.setItem(localKey,JSON.stringify(next));
      saved=next;presets(id);return true;
    }catch{notice('无法保存到本机，请检查可用空间。',true);return false}
  }
  function savePreset(remove=false){
    const id=q('preset').value,idx=id.startsWith('s')?Number(id.slice(1)):-1;
    if(remove&&!saved[idx])return;
    if(!remove)try{params(form,true)}catch(e){notice(msg(e),true);return}
    const panel=host;
    dialog(remove?'移除改造方案':'保存改造方案',`<div class="cf-save-box">
      ${remove?'<p>从本机移除「'+esc(saved[idx].name)+'」？正在生效的改造不受影响。</p>':
      '<p>只保存属性和时长，不会保存生物、坐标或存档信息。</p><input maxlength="32" placeholder="如 采矿区巨兽" aria-label="方案名称" id="cf-title">'}
      <p class="help" role="status"></p><div class="cf-actions"><button class="btn" data-action="close-dialog">取消</button>
      <button class="btn primary" data-cf-store>${remove?'移除':'保存'}</button></div></div>`);
    const box=document.querySelector('.cf-save-box'),entry=box.querySelector('input');
    entry?.focus();
    const ok=box.querySelector('[data-cf-store]');
    ok.onclick=()=>{
      if(host!==panel||!active())return;
      const title=entry?.value.trim();
      const hint=box.querySelector('[role=status]');
      if(!remove&&(!title||title.length>32||saved.some(s=>s.name===title))){
        hint.textContent=!title?'请填写方案名称。':'名称过长或已使用，请换个名称。';return;
      }
      const next=remove?saved.filter((_,i)=>i!==idx):[...saved,{name:title,form:{...form}}];
      if(storePresets(next,remove?'':'s'+(next.length-1))){
        box.closest('.dialog-overlay')?.remove();notice(remove?'已移除本机方案。':'方案已保存在本机。');
      }else hint.textContent='本机存储失败。';
    };
    if(entry)entry.onkeydown=e=>{if(e.key==='Enter'&&!e.isComposing)ok.click()};
  }
  function fillForm(){
    for(const k of ['scale','hp','max','minutes','seconds'])q(k).value=form[k];
    q('relative').value=form.relative?'yes':'no';
    for(const k of ['fill','manual'])q(k).checked=form[k];
    paintForm();
  }
  function validateAgainst(rows,s){
    if((s.scale!==null||s.max_hp!==null)&&rows.some(r=>r.health_only))return '所选中有仅支持当前生命的生物。';
    for(const a of rows){
      const cap=s.max_hp??a.max_hp, hp=s.fill?cap:(s.hp??a.hp),scale=s.relative?a.scale*s.scale:s.scale;
      if(hp>cap&&(s.max_hp!==null||s.hp!==null||s.fill))return `${a.name} #${a.serial} 的生命会超过上限，请设置合适的上限或选择补满。`;
      if(scale!==null&&(scale<.05-1e-6||scale>20.000001))return `${a.name} #${a.serial} 的目标倍率超出 0.05–20×。`;
    }
    return '';
  }
  function paintForm(){
    if(!active())return;
    const running=!!task?.running,blocked=busy||pendingStart||running;
    q('form').disabled=blocked;
    q('reset').disabled=blocked;
    q('hp').disabled=form.fill;
    q('hp').placeholder=form.fill?'按上限补满':'不改';
    q('timer').hidden=form.manual;
    q('hold').textContent=form.manual?'手动停止或正常关闭工具时恢复。切换存档会停止追踪。':'按实际时间计时，游戏暂停时仍会计时。';
    q('mode-hint').textContent=form.relative?'以每只原体型为基准':'留空保持原样';
    for(const b of host.querySelectorAll('[data-cf-size]'))b.setAttribute('aria-pressed',String(b.dataset.cfSize===form.scale));
    let issue='',summary='';
    const rows=selected();
    try{
      const s=params(form,true);
      issue=validateAgainst(rows,s);
      const hidden=rows.length-filtered().filter(r=>picked.has(r.key)).length;
      if(hidden>0)summary=`已选中筛选范围外的 ${hidden} 只，点击「只看已选」核对。`;
      else if(s.relative&&rows.length){
        const sizes=rows.map(r=>r.scale*s.scale);
        const small=Math.min(...sizes),large=Math.max(...sizes);
        summary='目标体型 '+mult(small)+(small!==large?' – '+mult(large):'');
      }else if(rows.length)summary='将改造 '+rows.length+' 只 · '+duration(s.seconds);
    }catch(e){issue=msg(e)}
    q('limits').hidden=blocked||!rows.some(r=>r.health_only)||(!form.scale&&!form.max);
    const b=q('preview');
    b.hidden=running;
    b.disabled=blocked||fetching||!ready(source)||!rows.length||!!issue||rows.length!==picked.size;
    const detail=q('note');
    detail.textContent=taskError||(bad&&note)||issue||note||(!running?(summary||'请选择左侧的生物。未设置的属性保持原样。'):'');
    detail.hidden=!detail.textContent;
    detail.classList.toggle('cf-bad',!!(taskError||issue||(note&&bad)));
    top('cf-map-open').disabled=fetching||!source||!ready(source)||busy;
    top('cf-refresh').disabled=fetching||busy||pendingStart;
    paintTask();
  }
  function formInput(e){
    const field=e.target;
    if(field.id==='cf-search'){search=field.value;page=0;note='';paintList(true);return}
    if(!field.closest('#cf-form')||field.id==='cf-preset')return;
    const k=field.id.slice(3);
    if(!Object.hasOwn(form,k))return;
    form[k]=field.type==='checkbox'?field.checked:k==='relative'?field.value==='yes':field.value;
    if(k==='fill'&&form.fill){form.hp='';q('hp').value=''}
    presets();notice();
  }
  function change(e){
    const el=e.target;
    if(el.id==='cf-kind'){kind=el.value;page=0;note='';paintList(true)}
    if(el.id==='cf-preset'&&el.value){
      const idx=Number(el.value.slice(1)),custom=el.value.startsWith('s');
      form={...(custom?saved[idx].form:templates[idx][1])};
      q('remove').hidden=!custom;note='';fillForm();
    }else if(el.id==='cf-preset')q('remove').hidden=true;
    if(el.id==='cf-all'){
      for(const r of onPage(filtered()))if(r.editable)el.checked?picked.add(r.key):picked.delete(r.key);
      if(!picked.size)onlyPicked=false;
      note='';paintList();
    }
  }


  const fields=spec=>[
    spec.scale!==null?(spec.relative?'按原体型 ':'指定体型 ')+mult(spec.scale):'',
    spec.fill?'按上限补满':spec.hp!==null?'当前生命 '+num(spec.hp):'',
    spec.max_hp!==null?'上限 '+num(spec.max_hp):''
  ].filter(Boolean).join(' · ');
  function verifySpec(a,b){
    return a&&b&&['scale','hp','max_hp','seconds','fill','relative'].every(k=>{
      const x=a[k],y=b[k];
      return x===y||(Number.isFinite(x)&&Number.isFinite(y)&&Math.abs(x-y)<=Math.max(0.000001,Math.abs(x)*1e-6));
    });
  }
  function verified(result,s,rows,spec){
    if(result?.ok!==true||result.read_only!==true||result.executed!==false||!same(result,s)||
       !keyOK(result.key)||!verifySpec(result.changes,spec)||!Array.isArray(result.rows)||result.rows.length!==rows.length)return false;
    return result.rows.every((v,i)=>{
      const a=rows[i],x=v?.before,y=v?.after;
      if(!v||!x||!y||v.key!==a.key||v.id!==a.id||v.serial!==a.serial||
        ![x.hp,x.max_hp,y.hp,y.max_hp,x.scale,y.scale].every(n=>Number.isFinite(n)&&n>0))return false;
      const max=spec.max_hp??x.max_hp;
      const expected={hp:spec.fill?max:(spec.hp??x.hp),max_hp:max,scale:spec.scale===null?x.scale:spec.relative?x.scale*spec.scale:spec.scale};
      return verifySpec(y,expected);
    });
  }
  function closeReview(){
    reviewNode?.closest('.dialog-overlay')?.remove();reviewNode=review=null;
  }
  function planChanged(s,rows,spec){
    if(!active()||source!==s||!ready(s)||task?.running||pendingStart)return true;
    try{return !verifySpec(params(form,true),spec)||rows.length!==picked.size||rows.some(x=>!picked.has(x.key))}
    catch{return true}
  }
  async function preview(){
    if(busy||pendingStart||task?.running||fetching||!ready(source))return;
    const rows=selected(),s=source,pos=request;
    if(!rows.length||rows.length!==picked.size)return;
    let spec;
    try{spec=params(form,true);const err=validateAgainst(rows,spec);if(err)throw Error(err)}
    catch(e){notice(msg(e),true);return}
    busy=true;notice('正在核对本局生物和目标属性…');
    try{
      const res=await invoke('preview_creature_forge',{pid:s.pid,world_session:s.world_session,keys:rows.map(a=>a.key),changes:spec});
      if(pos!==request||!active())return;
      if(planChanged(s,rows,spec)||!verified(res,s,rows,spec))throw Error(res?.error||'预览与本次选择不一致，请刷新后重新核对。');
      review=res;
      const hidden=rows.length-filtered().filter(x=>picked.has(x.key)).length;
      const large=res.rows.some(t=>t.after.scale>5||t.after.scale<0.2);
      const diff=(x,y,show)=>x===y?`<small>${show(y)}</small>`:`<small>${show(x)}</small> → <b>${show(y)}</b>`;
      const details=res.rows.map((r,i)=>`<tr>
        <td>${esc(rows[i].name)} <small>#${r.serial}</small></td>
        <td>${rows[i].health_only?'—':diff(r.before.scale,r.after.scale,mult)}</td>
        <td>${diff(r.before.hp,r.after.hp,num)}</td><td>${diff(r.before.max_hp,r.after.max_hp,num)}</td>
        </tr>`).join('');
      dialog('确认生物改造',`<div class="cf-review">
        <div class="cf-summary"><b>${rows.length} 只 · ${duration(spec.seconds)}</b><span>${fields(spec)}</span></div>
        ${hidden?`<p class="cf-caution">包含当前筛选范围外的 ${hidden} 只生物。</p>`:''}
        <div class="cf-diffs"><table><thead><tr><th>生物 / 编号</th><th>体型</th><th>当前生命</th><th>生命上限</th></tr></thead>
          <tbody>${details}</tbody></table></div>
        <p>只改造表中个体，不会追加走入区域的生物。停止时按实际开始时的数值恢复，已离场或死亡的个体会跳过。</p>
        ${spec.hp!==null||spec.fill?'<p>生效时会持续补回目标生命。恢复时会覆盖这段时间内的受伤或治疗结果。</p>':''}
        ${spec.max_hp!==null&&spec.hp===null&&!spec.fill?'<p>恢复旧上限时，超过上限的生命会一同回落。</p>':''}
        <p class="cf-caution">${large?'极端倍率可能遮挡画面。':''}游戏可能自动保存。请在换档前先停止改造，强制退出无法保证恢复。</p>
        <div class="cf-actions"><button class="btn" data-action="close-dialog">取消</button>
          <button class="btn primary" data-cf-confirm>确认改造 ${rows.length} 只</button></div>
        </div>`);
      reviewNode=document.querySelector('.cf-review');
      const go=reviewNode.querySelector('[data-cf-confirm]');
      go.onclick=()=>{
        if(!go.isConnected||go.disabled||pendingStart||res!==review)return;
        if(planChanged(s,rows,spec)){closeReview();notice('生物名单或本局状态已变化，请重新预览。',true);return}
        go.disabled=true;closeReview();start(s,res,rows.length);
      };
      note='';
    }catch(e){if(active()&&request===pos)notice(msg(e),true)}
    finally{if(request===pos){busy=false;paintForm()}}
  }

  function paintTask(){
    const t=task,running=!!t?.running;
    let shortcut=document.getElementById('cf-shortcut');
    if(!shortcut&&running){
      shortcut=document.createElement('button');
      shortcut.type='button';shortcut.id='cf-shortcut';
      shortcut.onclick=openPage;
      document.getElementById('footer-status')?.before(shortcut);
    }
    const left=running?(t.starting?'核对中':t.stopping?'正在恢复':t.remaining==null?'手动停止':clock(t.remaining)):'';
    if(shortcut){shortcut.hidden=!running||active();shortcut.textContent='生物改造 · '+left}
    if(!active())return;
    const card=q('task');
    card.hidden=!t;
    q('stop').hidden=!running;
    q('stop').disabled=busy||!!t?.stopping;
    q('stop').textContent=t?.stopping?'正在恢复…':'停止并恢复';
    if(!t)return;
    card.classList.toggle('cf-issue',!!t.failed||!!t.lost?.length);
    const count=t.count-(t.lost?.length||0);
    q('phase').textContent=running?`${t.starting?'准备改造':t.stopping?'正在停止':'改造中'} · ${count} 只`:
      t.failed?'改造已停止，请核对':t.applied?'改造已结束':'改造未执行';
    q('remaining').textContent=left;
    const lost=t.lost?.length?' 跳过 '+t.lost.slice(0,5).map(x=>'#'+x).join('、')+(t.lost.length>5?' 等':'')+'。':'';
    q('outcome').textContent=(running&&!t.stopping&&!t.starting?fields(t.changes):t.message||'正在核对生物…')+lost;
  }
  function acceptTask(result){
    const next=result?.task;
    if(!next||!int(next.id,1,Number.MAX_SAFE_INTEGER)||typeof next.running!=='boolean'||
       !int(next.count,1,20000)||!Array.isArray(next.lost)||!next.changes||
       (task&&next.id<task.id)||(task&&next.id===task.id&&!task.running&&next.running))return;
    const before=task;
    task=next;taskError='';
    const changed=before?.id!==next.id||before.running!==next.running||before.lost?.length!==next.lost.length;
    if(changed){
      activeKeys=new Set(next.running&&Array.isArray(next.keys)?next.keys:[]);
      if(!next.running||!activeKeys.size)trackingOnly=false;
      if(active())paintList();
    }
    if(active()&&same(source,next)&&next.running&&!next.starting&&next.applied&&
       (!before?.applied||before.id!==next.id)&&!fetching)scheduleStats();
    if(active()){
      if(before?.running!==next.running)paintForm();else paintTask();
    }else paintTask();
    if(before?.running&&!next.running){
      afterChange();
      if(active()&&same(next,source))scheduleStats();
      else if(!active())toast('生物改造 · '+next.message);
    }
    planPoll();
  }
  function planPoll(){
    clearTimeout(pollTimer);
    if(task?.running||taskError)pollTimer=setTimeout(checkTask,taskError?2000:700);
  }
  async function checkTask(){
    const rev=++pollRevision;
    try{
      const r=await invoke('creature_forge_status',{});
      if(rev!==pollRevision)return;
      if(!r?.ok)throw Error('暂时无法核对任务，请刷新。');
      taskError='';
      if(r.task)acceptTask(r);
      else{task=null;activeKeys.clear();trackingOnly=false;if(active())paintList();paintTask()}
    }catch(e){if(rev===pollRevision){taskError=msg(e);paintForm();planPoll()}}
  }
  async function start(s,previewResult,count){
    if(pendingStart||!ready(s)||task?.running)return;
    ++pollRevision;
    pendingStart=true;notice('正在申请改造，等待游戏回读…');
    try{
      const r=await invoke('start_creature_forge',{pid:s.pid,world_session:s.world_session,key:previewResult.key,count,confirmed:true});
      if(!r?.ok||!same(r.task,s)||r.task.count!==count||!verifySpec(r.task.changes,previewResult.changes))
        throw Error(r?.error||'未能确认改造结果，请先刷新查看。');
      acceptTask(r);
      note='';picked.clear();onlyPicked=false;
      if(active()){paintList();if(!r.task.running)scheduleStats()}
      afterChange();
    }catch(e){
      if(active()&&same(source,s))notice(msg(e),true);else toast(msg(e));
      checkTask();
    }finally{pendingStart=false;paintForm();refreshDue()}
  }
  async function stop(){
    if(!task?.running||busy||task.stopping)return;
    const id=task.id;busy=true;++pollRevision;clearTimeout(pollTimer);
    paintForm();
    try{
      const result=await invoke('stop_creature_forge',{id});
      if(!result?.ok||result.task?.id!==id)throw Error(result?.error||'未能确认任务状态，请重新读取。');
      acceptTask(result);
    }catch(e){taskError=msg(e);checkTask()}
    finally{busy=false;paintForm();planPoll();refreshDue()}
  }


  function closeMap(){
    ++mapRequest;camera?.destroy();camera=null;
    mapRoot?.closest('.dialog-overlay')?.remove();mapRoot=null;
  }
  async function showMap(focus){
    if(!active()||!ready(source)||busy||fetching)return;
    closeMap();
    const rev=mapRequest,src=source;
    const here=focus?{x:focus.col,y:focus.row,radius:0}:scope?{...scope}:null;
    const limit=Math.max(src.width,src.height);
    dialog('地图选取',`<div class="cf-map">
      <div class="cf-map-caption"><b id="cf-terrain">本局地图</b><span>${src.width} × ${src.height}</span>
      <div class="cf-legend"><span>可改造</span><span>范围内</span></div>
      <div id="cf-map-tools" hidden>
        <button class="btn small" id="cf-zoom-out" aria-label="缩小地图">−</button><span class="mono" id="cf-zoom">100%</span>
        <button class="btn small" id="cf-zoom-in" aria-label="放大地图">＋</button><button class="btn small" id="cf-fit">全图</button>
      </div></div>
      <div class="cf-stage"><canvas id="cf-canvas" aria-label="点击选择中心，滚轮缩放，拖动平移" hidden></canvas>
      <span class="help" id="cf-empty-map">正在加载地图…</span><span id="cf-empty" hidden></span></div>
      <div class="cf-map-meta" id="cf-map-status" hidden><span id="cf-hover"></span><span>左键选中心 · 滚轮缩放 · 拖动平移</span></div>
      <div class="cf-where">
        <label>列 X<input id="cf-x" aria-label="中心列" type="number" step="1" min="0" max="${src.width-1}" placeholder="0–${src.width-1}" value="${here?.x??''}"></label>
        <label>行 Y<input id="cf-y" aria-label="中心行" type="number" step="1" min="0" max="${src.height-1}" placeholder="0–${src.height-1}" value="${here?.y??''}"></label>
        <label>半径<input id="cf-radius" type="number" min="0" max="${limit}" step="1" value="${here?.radius??5}"></label>
        <input id="cf-range" aria-label="调节范围半径" type="range" min="0" value="${here?.radius??5}" max="${limit}">
        <button class="btn small" id="cf-center">定位</button>
      </div>
      <div class="cf-region"><b id="cf-hit"></b><span id="cf-area-hint"></span></div>
      <div class="cf-actions">
        <button class="textbtn" id="cf-whole">清除范围</button><span class="spacer"></span>
        <button class="btn" data-action="close-dialog">取消</button>
        <button class="btn" id="cf-filter-area">仅筛选</button>
        <button class="btn primary" id="cf-take-area">只选范围内</button>
      </div>
    </div>`);
    const panel=mapRoot=document.querySelector('.cf-map'),el=id=>panel.querySelector('#cf-'+id);
    const valid=()=>active()&&panel.isConnected&&rev===mapRequest&&source===src&&ready(src);
    const observer=new MutationObserver(()=>{if(!panel.isConnected){observer.disconnect();if(mapRoot===panel)closeMap()}});
    observer.observe(panel.closest('.dialog-overlay').parentElement,{childList:true});
    const targets=filtered(null,true);
    let area=null,candidates=[];
    function redraw(){
      const x=el('x').valueAsNumber,y=el('y').valueAsNumber,radius=el('radius').valueAsNumber;
      area=int(x,0,src.width-1)&&int(y,0,src.height-1)&&int(radius,0,limit)?{x,y,radius}:null;
      if(int(radius,0,limit))el('range').value=radius;
      const visible=area?targets.filter(r=>matches(r,area)):[];
      candidates=visible.filter(r=>r.editable);
      el('center').disabled=!camera||!area;
      el('filter-area').disabled=!area||!valid();
      el('take-area').disabled=!valid()||!candidates.length;
      el('take-area').textContent=`只选范围内 ${candidates.length} 只`;
      const d=2*radius+1;
      el('hit').textContent=area?`中心 (${x}, ${y}) · 匹配 ${visible.length} 只，可改 ${candidates.length} 只`:'请点地图或填写中心坐标和半径';
      el('area-hint').textContent=(search||kind?'沿用当前搜索和分类。':'')+
        (area?(radius===0?'只选这一格。':`上下左右各 ${radius} 格，最多 ${d} × ${d} 格。`):'选择正方形范围。')+
        (picked.size?'「只选」会替换已有勾选。':'不会自动改造。');
      camera?.update([]);
    }
    function overlay(ctx,v){
      const k=v.size;
      if(area){
        const x=(area.x-area.radius-v.left)*k,y=(area.y-area.radius-v.top)*k,d=(area.radius*2+1)*k;
        ctx.fillStyle='rgba(238,184,102,.17)';ctx.fillRect(x,y,d,d);
        ctx.strokeStyle='#ffd379';ctx.lineWidth=2;ctx.strokeRect(x,y,d,d);
      }
      for(const r of targets){
        const x=(r.col+.5-v.left)*k,y=(r.row+.5-v.top)*k;
        if(x<0||y<0||x>v.width||y>v.height)continue;
        ctx.fillStyle=!r.editable?'#9da9ac':area&&matches(r,area)?'#ffd379':'#9af2cd';
        ctx.strokeStyle='#142126';ctx.lineWidth=1.1;
        ctx.beginPath();ctx.arc(x,y,Math.min(6,Math.max(2.5,k*.27)),0,Math.PI*2);ctx.fill();ctx.stroke();
      }
      if(area){
        const x=(area.x+.5-v.left)*k,y=(area.y+.5-v.top)*k;
        ctx.lineWidth=2;ctx.strokeStyle='#fff4d9';ctx.beginPath();ctx.arc(x,y,8,0,Math.PI*2);ctx.stroke();
      }
    }
    el('range').oninput=()=>{el('radius').value=el('range').value;redraw()};
    ['radius','x','y'].forEach(k=>el(k).oninput=redraw);
    el('center').onclick=()=>{if(area)camera?.focus([area.x,area.y])};
    el('whole').onclick=()=>{if(valid()){scope=null;onlyPicked=false;page=0;note='';closeMap();paintList(true)}};
    function use(pick){
      if(!valid()||!area||pick&&!candidates.length)return;
      scope={...area};page=0;onlyPicked=false;note='';
      if(pick)picked=new Set(candidates.map(x=>x.key));
      closeMap();paintList(true);
    }
    el('filter-area').onclick=()=>use(false);
    el('take-area').onclick=()=>use(true);
    redraw();
    try{
      const grid=model||await invoke('map_scan',{});
      if(!valid())return;
      if(!grid?.ok||!same(src,grid)||src.width!==grid.width||src.height!==grid.height||
        grid.cells!==grid.width*grid.height||!['front','w2','water'].every(k=>Array.isArray(grid[k])&&grid[k].length===grid.cells))
        throw Error('地图与名单未能对应，请刷新后重新选取。');
      model=grid;
      el('empty-map').hidden=true;
      camera=window.CTWDirectorMap({canvas:el('canvas'),grid,terrain:grid,mapPalette,mapViewport,prefix:'cf',overlay,
        onPick:([x,y])=>{if(valid()){el('x').value=x;el('y').value=y;redraw()}}});
      if(focus)camera.focus([focus.col,focus.row]);
      redraw();
    }catch(e){if(valid()){el('empty-map').hidden=false;el('empty-map').textContent=msg(e)+' 可手动填写坐标。'}}
  }


  function click(e){
    const button=e.target.closest('button'),id=button?.id;
    if(button?.disabled)return;
    const tr=e.target.closest('tr[data-cf-index]');
    if(tr){
      if(fetching||pendingStart)return;
      const a=onPage(filtered())[Number(tr.dataset.cfIndex)];
      if(!a)return;
      if(e.target.closest('[data-cf-locate]'))return showMap(a);
      if(!a.editable)return notice(a.reason||'该生物目前仅可查看。',true);
      if(picked.has(a.key))picked.delete(a.key);else picked.add(a.key);
      note='';if(!picked.size)onlyPicked=false;
      if(onlyPicked||!picked.size)paintList();else paintSelection();
      return;
    }
    if(!button)return;
    if(button.hasAttribute('data-cf-size')){
      form.scale=button.dataset.cfSize;
      form.relative=false;
      presets();note='';fillForm();return;
    }
    switch(id){
      case 'cf-preview':return preview();
      case 'cf-stop':return stop();
      case 'cf-save':return savePreset();
      case 'cf-remove':return savePreset(true);
      case 'cf-reset':form=normal();note='';presets();fillForm();return;
      case 'cf-prev':page--;paintList(true);return;
      case 'cf-next':page++;paintList(true);return;
      case 'cf-scope':scope=null;break;
      case 'cf-track':
        trackingOnly=!trackingOnly;
        if(trackingOnly){onlyPicked=false;scope=null;kind=search='';q('kind').value=q('search').value=''}
        break;
      case 'cf-match':for(const r of filtered())if(r.editable)picked.add(r.key);break;
      case 'cf-picked':
        onlyPicked=!onlyPicked;
        if(onlyPicked){trackingOnly=false;scope=null;kind=search='';q('kind').value=q('search').value=''}
        break;
      case 'cf-clear':picked.clear();onlyPicked=false;break;
      case 'cf-drop-limited':
        for(const r of selected())if(r.health_only)picked.delete(r.key);
        if(!picked.size)onlyPicked=false;
        break;
      case 'cf-heal-only':
        form={...form,scale:'',max:'',relative:false,fill:!form.hp};
        presets();note='';fillForm();return;
      default:return;
    }
    note='';page=0;paintList(true);
  }

  function resetSelection(){
    source=model=scope=null;kind=search=note='';bad=trackingOnly=readDue=false;
    page=0;onlyPicked=false;picked.clear();
    if(active()){q('kind').value=q('search').value=''}
  }
  async function update(force=false){
    if(!active())return;
    const c=connection(),k=[c.pid,c.build,c.world_session,c.issue,c.connected,c.writable,c.actual_read_only_build,c.read_only_build].join('|');
    const changed=session!==k;session=k;
    if(changed){
      closeReview();closeMap();++request;
      fetching=busy=false;
      if(source&&!ready(source))resetSelection();
    }else if(fetching||busy||!force&&source&&(!readDue||reviewNode?.isConnected||mapRoot?.isConnected))return;
    if(!writable()||!c.world_session){
      resetSelection();
      note=!c.connected?'未连接游戏，请先进入存档地图。':c.build!==27594712?'生物改造支持 Steam 27594712。':'本局尚未就绪，请进入存档地图后刷新。';
      bad=true;paintList(true);
      if(task?.running)planPoll();
      return;
    }
    const rev=++request;
    readDue=false;fetching=true;note='';bad=false;
    if(force){closeReview();closeMap();model=null}
    paintList();
    try{
      const r=await invoke('read_creature_forge',{});
      if(rev!==request||!active())return;
      if(!validList(r))throw Error(r?.error||'本局生物名单未能核实，请重新读取。');
      populate(r);
      if(r.task)acceptTask(r);
      else if(!task?.running||!same(task,r)){task=null;activeKeys.clear();trackingOnly=false}
    }catch(e){
      if(rev!==request||!active())return;
      resetSelection();note=msg(e);bad=true;
    }finally{
      if(rev===request){fetching=false;paintList(true);refreshDue()}
    }
  }

  function mount(next){
    if(!next){paintTask();return}
    host=next;host.innerHTML=initial();
    host.onclick=click;host.oninput=formInput;host.onchange=change;
    top('cf-refresh').onclick=async()=>{
      if(busy||pendingStart||fetching)return;
      top('cf-refresh').disabled=true;
      try{await refresh()}finally{if(host===next&&active())update(true)}
    };
    top('cf-map-open').onclick=()=>showMap(null);
    presets();fillForm();update();
  }
  function leave(){
    if(!host)return;
    ++request;closeReview();closeMap();
    document.querySelector('.cf-save-box')?.closest('.dialog-overlay')?.remove();
    host.onclick=host.onchange=host.oninput=null;host=null;
    resetSelection();session='';busy=fetching=false;paintTask();
  }
  return {mount,leave,update,take};
};
