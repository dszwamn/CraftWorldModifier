// One camera per world, one planner per open dialog. A review never survives
// a change of species, selection, mode, map or session.
window.CTWCreaturePicker=(()=>{
  'use strict';
  const dedicatedNames={imp_cargo:'搬运小精灵',hero_werewolf:'狼人沃尔夫 · 变身形态',ww_shield_beetle_tail:'持盾者 · 盾甲虫尾部'};
  const labels={monster:'怪物',boss:'首领',animal:'动物',water:'水生',hero:'英雄',pet:'宠物',resident:'居民',ally:'友军'};
  // Exact inventory IDs from HeroStatueBehaviour in data/items_5.xml.
  // The scientist and the werewolf do not follow the hero ID naming pattern.
  const statues=new Map([
    ['hero_monkey_king','monkey_king_statue'],['hero_frog','hero_frog_statue'],
    ['hero_priestess','hero_priestess_statue'],['hero_scientist','hero_scientist_satue'],
    ['hero_dragon_mage','hero_dragon_mage_statue'],['hero_barry','hero_barry_statue'],
    ['hero_magni','hero_magni_statue'],['hero_girl_nature','hero_girl_nature_statue'],
    ['hero_skjall','hero_werewolf_statue'],['hero_werewolf','hero_werewolf_statue']
  ]);
  function dedicated(c){
    if(c.hero)return null;
    if(c.policy==='dedicated'&&['worker','worker_female'].includes(c.id))
      return {type:'dwarf',key:c.id==='worker_female'?'female':'male',tag:'居民',label:'打开生成矮人',text:'打开后自动选好性别。还可以指定姓名和技能，再确认生成。'};
    if(c.policy==='dedicated'&&c.kind==='pet')
      return {type:'pet',key:c.id,tag:'宠物',label:'打开宠物管理',text:'宠物需要归属。可以从主门出发，也可以在宠物管理中选择出生点。'};
    if(c.policy==='dependent'&&statues.has(c.id))
      return {type:'statue',key:statues.get(c.id),tag:'雕像',label:'在库存中查看雕像',
        text:(c.id==='hero_werewolf'?'狼人是英雄的变身形态，可通过原英雄的雕像招募。':'英雄需要通过雕像招募。')+'在库存中找到雕像后，回到游戏放置。'};
    return null;
  }
  // Related entries are only navigation, never a replacement submission.
  const related=new Map([
    ['hero_werewolf','hero_skjall'],['ww_shield_beetle_tail','ww_shield_beetle'],
    ...['tentacles_weak','tentacles_middle','tentacles_strong'].map(id=>[id,'kraken']),
    ['imp_cargo','imp'],['worm','worm_dig'],
    ['beetle_boss_stage1','beetle_queen'],['beetle_boss_stage2','beetle_queen'],
    ['rage_pirate_boss','rage_pirate_skeleton_1']
  ]);
  const palette={'?':'#10161c','#':'#866047','~':'#397ba2','.':'#223640','^':'#344449',
    '!':'#10161c','+':'#77dfb0','-':'#35434c'};
  const issue={'?':'未探索','#':'有前景方块','~':'水深或环境不合适','.':'这里无法落脚',
    '^':'上方空间不够','!':'地图边界','-':'地面或净空不合适','+':''};
  const copy=p=>({col:p.col,row:p.row});
  const eq=(a,b)=>a?.col===b?.col && a?.row===b?.row;
  const key=p=>p.col+','+p.row;
  const display=p=>'('+p.col+', '+p.row+')';
  const clamp=(a,lo,hi)=>Math.max(lo,Math.min(hi,a));
  function element(tag,cls,text){
    const el=document.createElement(tag);if(cls)el.className=cls;if(text!=null)el.textContent=text;return el;
  }
  function speciesMap(map,profile){
    const {width:w,height:h}=map;
    const site=profile.area;
    if(site&&(!Array.isArray(site)||site.length!==3||site.some(n=>!Number.isInteger(n)||n<0||n>30)||!profile.single_only||!profile.site_hint))
      throw Error('专属场地信息不完整，请重新读取');
    const source=site?map.sites?.[profile.habitat]:profile.hero&&!profile.hero.marker?map.hero_terrain:profile.habitat==='lake'?map.lake_terrain:
      profile.habitat==='cave'?map.cave_terrain:profile.water?map.water_terrain:map.terrain;
    if(!Number.isInteger(w)||!Number.isInteger(h)||w<3||h<3||w*h>200000||typeof source!=='string'||
      source.length!==w*h||typeof map.headroom!=='string'||map.headroom.length!==w*h)throw Error('本局地形数据不完整');
    const chars=source.split('');
    if(!site&&!profile.water&&profile.habitat!=='lake'){
      const fits=n=>Number(map.headroom[n])>=profile.height;
      for(let i=0;i<chars.length;i++){
        if(chars[i]!=='+' ) continue;
        if(!fits(i)||profile.wide&&(!fits(i-1)||!fits(i+1)))chars[i]='-';
      }
    }
    const terrain=chars.join('');
    const available=chars.filter(c=>c==='+').length;
    // Ground-based encounters use the normal snap control. For a body
    // centred on a point, never snap a click to a distant column or row.
    return {width:w,height:h,terrain,available,site,
      centered:!!site&&(site[2]>0||profile.habitat==='worm')};
  }

  const limit=16;
  const layouts={free:'自由点选',same:'同点多只',horizontal:'横排',vertical:'竖排',grid:'方阵',diagonal:'斜排'};
  const directions={
    horizontal:['向右','向左'],vertical:['向下','向上'],
    diagonal:['右下','右上','左下','左上'],grid:['右下','右上','左下','左上']
  };
  const unique=points=>new Set(points.map(key)).size;
  const pointLabel=points=>points.length===1?display(points[0]):unique(points)===1?
    display(points[0])+' × '+points.length:unique(points)+' 处 · 共 '+points.length+' 只';
  const sameView=(old,owner,m)=>old&&old.id===owner.world_session&&old.pid===owner.pid&&old.width===m.width&&old.height===m.height;
  let lastView=null;
  function makePlanner(host,map,owner,changed,review,saved){
    const q=sel=>host.querySelector(sel);
    const w=map.width,h=map.height;
    const valid=p=>!!p&&Number.isInteger(p.col)&&Number.isInteger(p.row)&&p.col>=0&&p.row>=0&&p.col<w&&p.row<h;
    const gate=valid(map.gate)?copy(map.gate):null;
    const crowd=(map.nearby||[]).map(([col,row])=>({col,row})).filter(valid);
    const near=(a,b)=>{
      const [radius,above,below]=layer?.site||[0,0,0];
      return Math.abs(a.col-b.col)<=radius+1&&b.row>=a.row-above-1&&b.row<=a.row+below+1;
    };
    const view=sameView(lastView,owner,map)?lastView:
      {id:owner.world_session,pid:owner.pid,width:w,height:h,x:w/2,y:h/2,zoom:1,snap:true};
    lastView=view;
    const modes=Object.entries(layouts).map(([tag,title])=>
      '<button type="button" data-batch-mode="'+tag+'">'+title+'</button>').join('');
    host.innerHTML=
      '<div class="cm-bar"><div class="cm-layouts" role="group" aria-label="批量排列">'+modes+'</div>'+
        '<div class="cm-key"><span>可落脚</span><span>已选</span><span>不可用</span></div>'+
        '<div class="cm-history"><button type="button" class="textbtn" data-batch-undo title="撤销上次落点调整 (Ctrl+Z)">撤销</button>'+
        '<button type="button" class="textbtn" data-batch-clear>清空</button></div></div>'+
      '<div class="cm-view"><canvas tabindex="0" id="pet-map-canvas" data-placement-map aria-label="地图选点，滚轮缩放，右键拖动平移"></canvas>'+
        '<div class="cm-hud"><label class="cm-snap"><input type="checkbox" id="cm-snap" checked><span>自动贴地</span></label>'+
          '<button type="button" class="cm-jump" title="定位主门，不修改落点">定位主门</button>'+
          '<button type="button" class="cm-find-site" hidden title="定位最近的可选格，不会直接生成">找落点</button></div>'+
        '<div class="cm-zoom"><button type="button" data-zoom="out" aria-label="缩小">−</button>'+
          '<output class="mono" data-zoom-label></output><button type="button" data-zoom="in" aria-label="放大">＋</button>'+
          '<button type="button" data-zoom="fit">全图</button></div>'+
        '<div class="cm-tipline mono" data-placement-hover></div></div>'+
      '<div class="cm-guide"><span class="help" data-instructions></span><span class="help" data-batch-count></span></div>'+
      '<div class="cm-strip"><div class="bp-chips cm-chips" aria-label="已选生物"></div>'+
        '<button type="button" class="textbtn" data-batch-ground title="把现有落点垂直移到脚下地面，保留数量">全部贴地</button></div>'+
      '<div class="cm-options">'+
        '<div class="cm-coords"><label>X <input type="number" inputmode="numeric" data-x aria-label="地图列"></label>'+
        '<label>Y <input type="number" inputmode="numeric" data-y aria-label="地图行"></label></div>'+
        '<button type="button" class="btn small cm-floor" data-floor>贴地</button>'+
        '<div class="cm-manual"><button type="button" class="btn small" data-batch-add>添加</button>'+
        '<button type="button" class="btn small" data-batch-move>移动</button>'+
        '<button type="button" class="textbtn" data-batch-remove>移除</button></div>'+
        '<div class="cm-pattern">'+
        '<label class="cm-quantity">数量 <button type="button" data-count="-1" aria-label="减少一只">−</button>'+
        '<input type="number" min="1" max="16" step="1" id="entity-count" value="4" aria-label="生成数量">'+
        '<button type="button" data-count="1" aria-label="增加一只">＋</button></label>'+
        '<label data-space><span id="cm-gap">间距</span> <input type="number" min="1" max="32" step="1" id="entity-spacing" value="1"></label>'+
        '<label data-columns>列数 <input type="number" min="1" max="16" step="1" id="cm-columns" value="2"></label>'+
        '<select aria-label="排列方向" data-batch-direction></select>'+
        '<label class="cm-skip" title="按最小间距向前找，最多跳过 6 列，落点以地图和下方坐标为准"><input type="checkbox" id="cm-skip" checked>跳过障碍</label>'+
        '<button type="button" class="textbtn" data-batch-convert>转自由点</button></div>'+
      '</div>'+
      '<div class="cm-final"><span data-placement-note id="pet-point-feedback" role="status"></span>'+
      '<button type="button" data-review class="btn primary" disabled>核对落点</button></div>';
    const canvas=q('canvas'), x=q('[data-x]'),y=q('[data-y]'),snap=q('#cm-snap'),quantity=q('#entity-count');
    const skip=q('#cm-skip'),direction=q('[data-batch-direction]'),spacing=q('#entity-spacing'),cols=q('#cm-columns');
    const confirm=q('[data-review]'), chips=q('.cm-chips'),status=q('[data-placement-note]'),hover=q('[data-placement-hover]');
    for(const [field,n] of [[x,w],[y,h]]){
      field.min=0;field.max=n-1;field.step=1;field.placeholder='0–'+(n-1);
    }
    q('.cm-jump').hidden=!gate;
    snap.checked=view.snap;
    let mode=saved?.mode==='many'?'many':'one',profile,layer,shape='free',focus=-1,one=null,free=[],anchor=null;
    let mark=null;
    let points=[],active=-1,dirty=false,message='',trail=[],pending=0,pointer=null,ghost=null;
    const buffer=element('canvas');buffer.width=w;buffer.height=h;
    const ctx=canvas.getContext('2d'),tile=buffer.getContext('2d');
    const many=()=>mode==='many';
    const manual=()=>many()&&shape==='free';
    const at=p=>valid(p)?layer.terrain[p.row*w+p.col]:'!';
    const reason=p=>!valid(p)?'坐标超出地图':at(p)==='+'?'':layer.site&&at(p)!=='?'?
      (profile.habitat==='worm'?'通道不足或附近有需避开的方块':'范围内有障碍，或净空、地面不合适'):(issue[at(p)]??'地形不适合');
    const precise=()=>{
      const p={col:x.valueAsNumber,row:y.valueAsNumber};
      return valid(p)?p:null;
    };
    function fill(p){x.value=p?.col??'';y.value=p?.row??'';dirty=false;}
    const getSelected=()=>many()?(manual()?free[focus]:anchor):one;
    const numeric=(el,max)=>Number.isInteger(el.valueAsNumber)&&el.valueAsNumber>=1&&el.valueAsNumber<=max;
    const invalidOptions=()=>many()&&!manual()&&(!numeric(quantity,limit)||
      shape!=='same'&&(!numeric(spacing,32)||shape==='grid'&&!numeric(cols,limit)));
    const snapshot=()=>({mode,one:one&&copy(one),free:free.map(copy),focus,shape,anchor:anchor&&copy(anchor),
      n:quantity.value,space:spacing.value,cols:cols.value,dir:direction.selectedIndex,skip:skip.checked});
    function restore(v){
      one=v.one;free=v.free;anchor=v.anchor;focus=v.focus;shape=v.shape;
      skip.checked=v.skip!==false;quantity.value=v.n;spacing.value=v.space;cols.value=v.cols;
      layout();if(v.dir>=0)direction.selectedIndex=v.dir;
      fill(getSelected());
    }
    function saveStep(){
      if(trail.length>=50)trail.shift();
      trail.push(snapshot());
    }
    if(saved)restore(saved);
    function raster(){
      for(let i=0;i<layer.terrain.length;i++){
        const active=layer.terrain[i]==='+';
        tile.fillStyle=host.dataset.tracking==='true'&&active?palette['.']:
          layer.centered&&active&&profile.habitat!=='worm'?(map.terrain[i]==='~'?'#27847e':'#286558'):
          palette[layer.terrain[i]]||palette['?'];
        tile.fillRect(i%w,Math.floor(i/w),1,1);
      }
    }
    // A click in air stops at the first surface in the same column. Clicking
    // the visible cap of the ground can snap to the cell directly above it.
    // No traversal through fog, a roof, a blocked level or unverified water.
    function landing(p){
      if(!valid(p))return null;
      if(!reason(p))return copy(p);
      if(layer.centered)return null;
      if(at(p)==='#'){
        for(let n=1;n<=3&&p.row>=n;n++){
          const above={col:p.col,row:p.row-n};
          if(at(above)==='+')return above;
          if(at(above)!=='#')break;
        }
        return null;
      }
      for(let row=p.row;row<h-1;row++){
        const atRow={col:p.col,row},code=at(atRow);
        if(code==='+')return atRow;
        if(code!=='.'&&!((profile.water||profile.habitat==='lake')&&code==='~'))break;
      }
      return null;
    }
    const projected=p=>!layer.centered&&snap.checked?(landing(p)||p):p;
    function pattern(){
      if(!anchor||invalidOptions())return [];
      const n=quantity.valueAsNumber, dir=direction.value,space=spacing.valueAsNumber;
      const dx=dir.includes('左')?-1:1,dy=dir.includes('上')?-1:1;
      const list=[];
      for(let i=0;i<n;i++){
        const a=shape==='grid'?i%cols.valueAsNumber:shape==='vertical'||shape==='same'?0:i;
        const b=shape==='grid'?Math.floor(i/cols.valueAsNumber):shape==='horizontal'||shape==='same'?0:i;
        const point=shape==='same'?copy(anchor):{col:anchor.col+a*space*dx,row:anchor.row+b*space*dy};
        if(i&&shape==='horizontal'&&snap.checked){
          const prev=list[i-1];
          // An optional surface walk measures the minimum gap from the
          // previous actual landing. Never move the user-entered anchor.
          const step={col:prev.col+space*dx,row:prev.row};
          let candidate=landing(step);
          if(skip.checked&&!candidate){
            for(let j=1;j<=6;j++){
              const test={col:step.col+j*dx,row:step.row};
              if(!valid(test)||at(test)==='?')break;
              const found=landing(test);
              if(found&&Math.abs(found.row-prev.row)<=3){candidate=found;break;}
            }
          }
          list.push(candidate||step);
        }else list.push(point);
      }
      return list;
    }
    function layout(){
      host.dataset.mode=mode;host.dataset.shape=shape;
      q('.cm-layouts').hidden=!many();q('.cm-key').hidden=many();
      q('.cm-strip').hidden=!many()||shape==='same';q('.cm-manual').hidden=!manual();
      q('.cm-pattern').hidden=!many()||manual();
      q('[data-columns]').hidden=shape!=='grid';
      q('[data-space]').hidden=direction.hidden=shape==='same';
      x.id=many()?'entity-col':'pet-point-x';y.id=many()?'entity-row':'pet-point-y';
      confirm.id=many()?'animal-plan':'pet-point-use';
      for(const b of host.querySelectorAll('[data-batch-mode]'))b.setAttribute('aria-pressed',String(shape===b.dataset.batchMode));
      direction.replaceChildren(...(directions[shape]||[]).map(t=>new Option(t,t)));
    }

    function redraw(hint=''){
      message=hint;
      points=manual()?free:many()?pattern():one?[one]:[];
      active=manual()?focus:points.length?0:-1;
      const invalid=points.findIndex(p=>!!reason(p));
      const chosen=points[active];
      const typed=precise();
      const edit=manual()&&dirty;
      const invalidText=(x.value||y.value)&&!typed;
      const optionError=invalidOptions();
      const surface=many()&&shape==='horizontal'&&snap.checked;
      q('.cm-skip').hidden=!surface;
      q('#cm-gap').textContent=surface&&skip.checked?'最小间距':'间距';
      q('.cm-snap').hidden=layer.centered;
      q('[data-floor]').hidden=layer.centered;
      q('.cm-find-site').hidden=!layer.site;
      q('.cm-find-site').disabled=!layer.available;
      q('.cm-key span').textContent=profile.habitat==='worm'?'通道起点':layer.centered?'可选中心':'可落脚';
      q('.cm-snap span').textContent=profile.water?'吸附深水':'自动贴地';
      q('[data-batch-count]').textContent=many()?points.length+' / '+limit+' 只 · '+unique(points)+' 处':w+' × '+h;
      q('[data-instructions]').textContent=layer.site?
        (profile.habitat==='worm'?'框线表示可能经过的通道。滚轮缩放，拖动平移。':layer.centered?'绿区点选中心，框线表示所需空间。滚轮缩放，拖动平移。':'在绿色格点选脚下位置，滚轮缩放，拖动平移。'):manual()?'单击加一只，按住左键沿地面连续选点，右键减一只或拖动平移':
        many()&&shape==='same'?'点一次确定全组落点，调整数量即可。滚轮缩放，拖动平移':
        surface?(skip.checked?'点击起点，沿地面排开。遇到障碍最多跳过 6 列，请核对实际落点':'点击起点，后续各列自动贴地。滚轮缩放，拖动平移'):
        many()?'单击设定起点，拖动平移，滚轮缩放。转自由点后可单独调整':
          '单击选点，滚轮缩放，拖动平移。手填坐标按原格核对';
      confirm.disabled=edit||!points.length||points.length>limit||invalid>=0||optionError||!!pointer;
      q('[data-batch-undo]').disabled=!trail.length;
      q('[data-batch-clear]').disabled=!getSelected()&&!points.length&&!x.value&&!y.value;
      q('[data-batch-add]').disabled=!typed||points.length>=limit;
      q('[data-batch-move]').disabled=!typed||!chosen||eq(typed,chosen);
      q('[data-batch-remove]').disabled=!chosen;
      q('[data-batch-convert]').disabled=!points.length||optionError;
      q('[data-count="-1"]').disabled=quantity.valueAsNumber<=1;
      q('[data-count="1"]').disabled=quantity.valueAsNumber>=limit;
      q('[data-floor]').textContent=profile.water||profile.habitat==='lake'?'吸附':'贴地';
      q('[data-floor]').disabled=!typed||!landing(typed)||eq(typed,landing(typed));
      q('[data-batch-ground]').textContent=profile.water?'全部吸附':'全部贴地';
      q('[data-batch-ground]').disabled=edit||!points.some(p=>landing(p)&&!eq(landing(p),p));
      let feedback='';
      if(optionError)feedback='请检查数量、间距和列数，每批最多 16 只';
      else if(invalidText)feedback='请填写地图内的整数 X 和 Y';
      else if(edit)feedback=typed?'点击添加或移动以确认坐标 '+display(typed):'请输入完整坐标';
      else if(invalid>=0)feedback='第 '+(invalid+1)+' 只 '+display(points[invalid])+' · '+reason(points[invalid]);
      else if(!points.length)feedback=layer.site?profile.site_hint:profile.habitat==='cave'?'选主门下方至少 20 格的深层空地，距主门 30 格、同类 40 格以上':profile.water?'请点击水面或选择深水格':snap.checked?'点击地面或上方空中，自动找到脚下的落点':'请选择绿色格，或直接输入 X 和 Y';
      else {
        const info=[];
        if(gate&&points.some(p=>near(p,gate)))info.push('靠近主门');
        if(crowd.some(a=>points.some(p=>near(a,p))))info.push('附近有生物');
        feedback=pointLabel(points)+(info.length?' · '+info.join('，'):'');
      }
      status.textContent=message||feedback;
      status.dataset.invalid=String(invalid>=0||optionError||!!invalidText||!!message);
      status.title=status.textContent;
      chips.replaceChildren();
      if(many()&&shape!=='same'){
        if(!points.length)chips.append(element('span','help',manual()?'在地图上自由点选，也可重复点同一格':'点击地图设置起点'));
        points.forEach((p,i)=>{
          const chip=element('button','mono',(i+1)+'  '+display(p));
          chip.type='button';chip.setAttribute('aria-label','第 '+(i+1)+' 点 · '+display(p));
          chip.title=(reason(p)||'定位')+' · '+display(p);
          chip.dataset.invalid=String(!!reason(p));chip.setAttribute('aria-pressed',String(i===active));
          chip.onclick=()=>{
            if(manual()){focus=i;fill(p);redraw();}
            if(valid(p))locate(p);
          };
          chips.append(chip);
        });
        const button=chips.children[active];
        if(button){
          const x=button.offsetLeft-chips.offsetLeft;
          if(x<chips.scrollLeft)chips.scrollLeft=x;
          if(x+button.offsetWidth>chips.scrollLeft+chips.clientWidth)chips.scrollLeft=x+button.offsetWidth-chips.clientWidth;
        }
      }
      draw();
    }
    function activate(p){
      if(manual())focus=clamp(focus,0,free.length-1);
      if(!free.length)focus=-1;
      fill(p||getSelected());redraw();
    }
    function selectShape(next){
      if(next===shape)return;
      changed();saveStep();
      const current=getSelected();
      if(next==='free'){
        free=points.map(copy);focus=free.length?0:-1;
      }else anchor=current?copy(current):null;
      shape=next;layout();activate();
    }
    for(const b of host.querySelectorAll('[data-batch-mode]'))b.onclick=()=>selectShape(b.dataset.batchMode);
    q('[data-batch-convert]').onclick=()=>selectShape('free');
    q('[data-batch-undo]').onclick=()=>{
      if(!trail.length)return;
      changed();restore(trail.pop());redraw();
    };
    q('[data-batch-clear]').onclick=()=>{
      changed();saveStep();
      if(manual()){free=[];focus=-1;}else if(many())anchor=null;else one=null;
      activate();
    };
    function adjust(p,replace=false,record=true){
      mark=null;
      if(!valid(p))return redraw('坐标超出当前地图');
      if(manual()&&!replace&&free.length>=limit)return redraw('每批最多 16 只，右键点击落点可以减一只');
      if(manual()&&replace&&focus<0)return redraw('请先选择需要移动的点');
      if(manual()&&reason(p)){changed();return redraw(display(p)+' · '+reason(p));}
      changed();if(record)saveStep();
      if(!many())one=copy(p);
      else if(!manual())anchor=copy(p);
      else if(replace)free[focus]=copy(p);
      else {free.push(copy(p));focus=free.length-1;}
      activate();
    }
    function remove(i){
      if(!manual()||i<0||!free[i])return;
      changed();saveStep();free.splice(i,1);focus=Math.min(free.length-1,i);activate();
    }
    q('[data-batch-remove]').onclick=()=>remove(focus);
    q('[data-batch-add]').onclick=()=>adjust(precise());
    q('[data-batch-move]').onclick=()=>adjust(precise(),true);
    q('[data-floor]').onclick=()=>{
      const p=landing(precise());if(!p)return;
      if(manual()){changed();fill(p);dirty=true;redraw();}
      else adjust(p);
    };
    q('[data-batch-ground]').onclick=()=>{
      changed();saveStep();free=points.map(p=>landing(p)||copy(p));
      focus=Math.max(active,0);shape='free';layout();activate();
    };
    for(const el of [x,y]){
      el.oninput=()=>{
        changed();
        const p=precise();
        if(!many())one=p;
        else if(manual())dirty=!eq(p,free[focus])&&Boolean(x.value||y.value);
        else anchor=p;
        redraw();
      };
      el.onkeydown=e=>{
        if(e.key!=='Enter')return;
        e.preventDefault();e.stopPropagation();
        if(manual())q('[data-batch-add]').click();else if(!confirm.disabled)confirm.click();
      };
    }
    for(const el of [quantity,cols,spacing,direction]){
      el.oninput=()=>{changed();redraw();};
    }
    for(const el of host.querySelectorAll('[data-count]')){
      el.onclick=()=>{
        changed();saveStep();quantity.value=clamp((quantity.valueAsNumber||1)+Number(el.dataset.count),1,limit);
        redraw();
      };
    }
    skip.onchange=()=>{changed();redraw();};
    snap.onchange=()=>{view.snap=snap.checked;changed();ghost=null;redraw();};
    confirm.onclick=()=>{if(!confirm.disabled&&!pointer)review(points.map(copy));};

    function camera(){
      const cw=canvas.clientWidth,ch=canvas.clientHeight;
      const scale=Math.min(cw/w,ch/h)*view.zoom;
      const left=cw/2-view.x*scale,top=ch/2-view.y*scale;
      return {cw,ch,scale,left,top};
    }
    function center(x,y){
      const {cw,ch,scale}=camera();
      if(!scale)return;
      const a=Math.min(w/2,cw/scale*.5),b=Math.min(h/2,ch/scale*.5);
      view.x=clamp(x,a,w-a);view.y=clamp(y,b,h-b);
    }
    function locate(p){
      view.zoom=Math.max(3,view.zoom);center(p.col+.5,p.row+.5);draw();
    }
    function zoomTo(ratio,x=canvas.clientWidth/2,y=canvas.clientHeight/2){
      const before=camera();if(!before.scale)return;
      view.zoom=clamp(ratio,1,32);
      const after=camera();
      center(view.x+(x-before.cw/2)*(1/before.scale-1/after.scale),
             view.y+(y-before.ch/2)*(1/before.scale-1/after.scale));
      draw();
    }
    q('.cm-jump').onclick=()=>{if(gate)locate(gate);};
    q('.cm-find-site').onclick=()=>{
      if(pointer||!layer?.site||!layer.available||many())return;
      const from=precise()||{col:view.x-.5,row:view.y-.5};
      let best=null,score=Infinity;
      const margin=layer.site[0]+1;
      // A suggestion avoids the warehouse when there is room. Manual
      // placements near it are still allowed and receive a proximity note.
      const preferDistance=!one&&view.zoom<=1&&gate;
      for(let i=layer.terrain.indexOf('+');i>=0;i=layer.terrain.indexOf('+',i+1)){
        const col=i%w,row=Math.floor(i/w);
        // Prefer space near the view or typed coordinate over a distant
        // point at the map edge. Repeated clicks move to another site.
        const d=(from.col-col)**2+(from.row-row)**2;
        const crowded=preferDistance&&((col-gate.col)**2+(row-gate.row)**2<(margin+12)**2);
        const v=d+(crowded?1e5:0)+(one&&d<margin*margin&&layer.available>1?1e6:0)+(one&&d===0?1e6:0);
        if(v<score){score=v;best={col,row};}
      }
      if(!best)return;
      ghost=null;adjust(best);locate(best);
      const {cw,ch,scale}=camera(),[r,u,d]=layer.site;
      if(scale>0)zoomTo(Math.max(1,Math.min(view.zoom,cw*view.zoom/(scale*(r*2+5)),ch*view.zoom/(scale*((Math.max(u,d)+2)*2+1)))));
    };
    q('[data-zoom="fit"]').onclick=()=>zoomTo(1);
    q('[data-zoom="in"]').onclick=()=>zoomTo(view.zoom*1.5);
    q('[data-zoom="out"]').onclick=()=>zoomTo(view.zoom/1.5);
    function hit(e){
      const box=canvas.getBoundingClientRect(),c=camera();
      const x=e.clientX-box.left,y=e.clientY-box.top;
      return {x,y,col:Math.floor((x-c.left)/c.scale),row:Math.floor((y-c.top)/c.scale)};
    }

    function draw(){
      if(pending||!layer)return;
      pending=requestAnimationFrame(()=>{pending=0;paint();});
    }
    function paint(){
      const {cw,ch,scale:k,left,top}=camera();
      if(!cw||!ch||!layer)return;
      const dpr=Math.min(2,devicePixelRatio||1),width=Math.round(cw*dpr),height=Math.round(ch*dpr);
      if(canvas.width!==width||canvas.height!==height){canvas.width=width;canvas.height=height;}
      ctx.setTransform(dpr,0,0,dpr,0,0);
      ctx.imageSmoothingEnabled=false;
      ctx.fillStyle='#101920';ctx.fillRect(0,0,cw,ch);
      ctx.drawImage(buffer,left,top,k*w,k*h);
      if(k>=13){
        ctx.beginPath();ctx.lineWidth=1;ctx.strokeStyle='#07121952';
        for(let col=0;col<=w;col++){ctx.moveTo(left+col*k,top);ctx.lineTo(left+col*k,top+h*k);}
        for(let row=0;row<=h;row++){ctx.moveTo(left,top+row*k);ctx.lineTo(left+w*k,top+row*k);}
        ctx.stroke();
      }
      const xAt=p=>left+(p.col+.5)*k,yAt=p=>top+(p.row+.5)*k;
      const footprint=(x,y,color,preview)=>{
        const [r,up,down]=layer.site;
        const box=[x-(r+.5)*k,y-(up+.5)*k,(r*2+1)*k,(up+down+1)*k];
        ctx.save();
        ctx.fillStyle=color+(preview?'20':'39');ctx.fillRect(...box);
        ctx.lineWidth=preview?1.5:2;
        if(preview)ctx.setLineDash([5,3]);
        ctx.strokeStyle=color;ctx.strokeRect(...box);
        ctx.restore();
      };
      const ring=(x,y,r,fill,stroke,size=1.5)=>{
        ctx.beginPath();ctx.arc(x,y,r,0,Math.PI*2);
        if(fill){ctx.fillStyle=fill;ctx.fill();}
        ctx.strokeStyle=stroke;ctx.lineWidth=size;ctx.stroke();
      };
      if(mark)ring(xAt(mark),yAt(mark),clamp(k*.63,8,24),null,'#63ceff',3);
      if(k>=8)for(const p of crowd)ring(xAt(p),yAt(p),clamp(k*.12,1.6,4),'#e2eff4','#1e363f',1);
      ctx.font='bold 11px system-ui';ctx.textAlign='center';ctx.textBaseline='middle';
      if(gate){
        const x=xAt(gate),y=yAt(gate);
        ring(x,y,clamp(k*.47,6,20),null,'#0c1922',4);
        ring(x,y,clamp(k*.47,6,20),null,'#f9c372',2);
        const ay=y+clamp(k*.48,7,20)+3;
        ctx.fillStyle='#10161dea';ctx.fillRect(x-16,ay,32,17);
        ctx.fillStyle='#ffd48c';ctx.fillText('主门',x,ay+8);
      }
      if(host.dataset.tracking==='true'){
        for(const [point,label,color] of [[profile.hero.site,'雕像','#ffca71'],[profile.hero.location,profile.hero.marker||'英雄','#87edcd']]){
          if(!valid(point))continue;
          const x=xAt(point),y=yAt(point);
          if(label==='雕像'){
            ctx.strokeStyle=color;ctx.lineWidth=2;ctx.strokeRect(x-k/2,y-k*1.5,k,k*2);
          }
          ring(x,y,clamp(k*.42,5,16),color,'#182a33',2);
          const ay=y-(label==='雕像'?1.55*k:clamp(k*.47,6,18))-10;
          ctx.fillStyle='#10161def';ctx.fillRect(x-18,ay-9,36,18);
          ctx.fillStyle=color;ctx.fillText(label,x,ay);
        }
      }
      if(ghost&&valid(ghost.raw)&&host.dataset.tracking!=='true'){
        const dest=ghost.point,p=ghost.raw,x=xAt(dest),y=yAt(dest),color=reason(dest)?'#fb8880':'#e7ffed';
        if(!eq(p,dest)){
          ctx.beginPath();ctx.setLineDash([3,4]);ctx.moveTo(xAt(p),yAt(p));ctx.lineTo(x,y);
          ctx.strokeStyle=color;ctx.lineWidth=1.5;ctx.stroke();ctx.setLineDash([]);
        }
        if(layer.site&&!points.some(p=>eq(p,dest)))footprint(x,y,color,true);
        const half=Math.max(3,k/2);
        ctx.strokeStyle=color;ctx.lineWidth=1.5;
        ctx.strokeRect(x-half,y-half-(profile.hero?k:0),half*2,half*2+(profile.hero?k:0));
      }
      const groups=new Map();
      points.forEach((p,index)=>{
        if(!valid(p))return;
        const id=key(p),mark=groups.get(id)||{p,i:index,n:0,chosen:false};
        mark.n++;mark.chosen||=index===active;groups.set(id,mark);
      });
      if(host.dataset.tracking!=='true')for(const mark of [...groups.values()].sort((a,b)=>Number(a.chosen)-Number(b.chosen))){
        const {p,i,n,chosen}=mark,x=xAt(p),y=yAt(p);
        const color=reason(p)?'#fb786f':'#ffca71';
        if(layer.site){
          footprint(x,y,color,false);
        }else if(profile.hero){
          const sx=x-k/2,sy=y-k*1.5;
          ctx.fillStyle=color+'60';ctx.fillRect(sx,sy,k,2*k);
          ctx.strokeStyle=color;ctx.lineWidth=1.5;ctx.strokeRect(sx,sy,k,2*k);
        }else if(k>=9){ctx.fillStyle=color+'50';ctx.fillRect(x-k/2,y-k/2,k,k);}
        ring(x,y,clamp(k*.32,3,8),color,'#17222a',1.4);
        if(chosen)ring(x,y,clamp(k*.4,6,12),null,'#ffefd2',1.5);
        if(n>1||chosen||k>=23){
          const label=profile.hero?'雕像':n>1?'×'+n:String(i+1),ay=y-(profile.hero?k*1.5:clamp(k*.55,6,18))-12;
          const width=label.length*(profile.hero?12:7)+10;
          ctx.fillStyle=chosen?color:'#12232b';ctx.beginPath();ctx.roundRect(x-width/2,ay-8,width,16,4);ctx.fill();
          ctx.fillStyle=chosen?'#16212b':color;ctx.fillText(label,x,ay);
        }
      }
      canvas.dataset.zoom=String(view.zoom);
      canvas.dataset.center=[view.x,view.y].join(',');
      q('[data-zoom-label]').textContent=Math.round(view.zoom*100)+'%';
      q('[data-zoom="in"]').disabled=view.zoom>=32;
      q('[data-zoom="out"]').disabled=view.zoom===1;
      hover.textContent=ghost?(eq(ghost.raw,ghost.point)?'':display(ghost.raw)+' → ')+display(ghost.point)+
        (reason(ghost.point)?' · '+reason(ghost.point):''):'';
    }
    function hoverAt(p){
      ghost=valid(p)&&host.dataset.tracking!=='true'?{raw:copy(p),point:projected(p)}:null;
      draw();
    }
    canvas.oncontextmenu=e=>e.preventDefault();
    canvas.addEventListener('wheel',e=>{
      e.preventDefault();e.stopPropagation();
      if(pointer)return;
      const p=hit(e);zoomTo(view.zoom*(e.deltaY<0?1.3:1/1.3),p.x,p.y);hoverAt(hit(e));
    },{passive:false});
    // Keep a stroke in a single undo step and sample crossed columns even
    // when the mouse moves faster than the event stream.
    function stroke(a,b){
      const d=Math.max(1,Math.abs(b.col-a.col),Math.abs(b.row-a.row));
      for(let i=0;i<=d&&free.length<limit;i++){
        const p=projected({col:Math.round(a.col+(b.col-a.col)*i/d),row:Math.round(a.row+(b.row-a.row)*i/d)});
        if(reason(p)||free.some(existing=>eq(existing,p)))continue;
        if(!pointer.recorded){changed();saveStep();pointer.recorded=true;}
        free.push(copy(p));focus=free.length-1;
      }
      if(pointer.recorded){fill(getSelected());redraw();}
    }
    canvas.onpointerdown=e=>{
      if(pointer||![0,1,2].includes(e.button)||host.inert)return;
      const from=hit(e),index=manual()?free.findLastIndex(p=>eq(p,from)):-1;
      canvas.focus({preventScroll:true});canvas.setPointerCapture(e.pointerId);
      pointer={id:e.pointerId,from,prev:from,index,button:e.button,cx:view.x,cy:view.y,moved:false,
        pan:e.button!==0||!manual()||e.altKey,recorded:false};
      confirm.disabled=true;e.preventDefault();
    };
    canvas.onpointermove=e=>{
      const p=hit(e);
      if(!pointer)return hoverAt(p);
      if(e.pointerId!==pointer.id)return;
      const dx=p.x-pointer.from.x,dy=p.y-pointer.from.y;
      if(Math.hypot(dx,dy)<4&&!pointer.moved)return;
      pointer.moved=true;
      if(pointer.pan){
        const {scale}=camera();
        center(pointer.cx-dx/scale,pointer.cy-dy/scale);
        ghost=null;canvas.style.cursor='grabbing';draw();
      }else{
        if(pointer.index<0)stroke(pointer.prev,p);
        pointer.prev=p;hoverAt(p);
      }
    };
    canvas.onpointerup=e=>{
      if(!pointer||pointer.id!==e.pointerId)return;
      const start=pointer,p=hit(e);
      if(start.moved&&!start.pan&&start.index<0)stroke(start.prev,p);
      pointer=null;canvas.style.cursor='';
      if(canvas.hasPointerCapture(e.pointerId))canvas.releasePointerCapture(e.pointerId);
      if(host.dataset.tracking==='true'){draw();return;}
      if(start.moved){
        if(!start.pan&&start.index>=0&&valid(p)){
          const dest=projected(p);
          if(reason(dest))redraw(display(dest)+' · '+reason(dest));
          else {focus=start.index;adjust(dest,true);}
        }else redraw();
      }else if(start.button===2&&manual()){
        const index=free.findLastIndex(t=>eq(t,projected(p)));
        if(index>=0)remove(index);else redraw();
      }else if(start.button===0&&valid(p)){
        const point=projected(p);
        if(reason(point)&&snap.checked&&manual()){changed();redraw(display(point)+' · '+reason(point));}
        else adjust(point);
      }else redraw();
      hoverAt(p);
    };
    canvas.onlostpointercapture=canvas.onpointercancel=e=>{
      if(!pointer||pointer.id!==e.pointerId)return;
      pointer=null;ghost=null;canvas.style.cursor='';redraw();
    };
    canvas.onpointerleave=()=>{if(!pointer){ghost=null;draw();}};
    canvas.onkeydown=e=>{
      if(pointer||host.dataset.tracking==='true')return;
      const delta={ArrowLeft:[-1,0],ArrowRight:[1,0],ArrowUp:[0,-1],ArrowDown:[0,1]}[e.key];
      if(e.ctrlKey&&e.key.toLowerCase()==='z')q('[data-batch-undo]').click();
      else if(manual()&&['Delete','Backspace'].includes(e.key))remove(focus);
      else if(delta){
        const p=getSelected();
        if(p){
          const target={col:p.col+delta[0],row:p.row+delta[1]};
          adjust(delta[0]?projected(target):target,manual());
        }
      }else return;
      e.preventDefault();e.stopPropagation();
    };
    const observer=new ResizeObserver(()=>{if(canvas.clientWidth&&canvas.clientHeight)draw();});
    observer.observe(canvas);
    return {
      update(next,kind){
        if(pointer){const id=pointer.id;pointer=null;if(canvas.hasPointerCapture(id))canvas.releasePointerCapture(id);}
        ghost=null;canvas.style.cursor='';
        const nextMode=mode!==next;
        if(nextMode){
          const source=getSelected();
          if(next==='many'&&source&&free.length===0&&shape==='free'){free=[copy(source)];focus=0;}
          if(next==='many'&&source&&shape!=='free'&&!anchor)anchor=copy(source);
          if(next==='one'&&source)one=copy(source);
          mode=next;trail=[];
        }
        mark=null;host.querySelector('.cm-hero-bar')?.remove();
        host.dataset.tracking=String(!!kind.hero&&!kind.enabled);
        layer=speciesMap(map,kind);profile=kind;host.dataset.centered=String(layer.centered);host.dataset.tunnel=String(kind.habitat==='worm');
        confirm.textContent=kind.hero?'核对雕像位置':'核对落点';
        const dir=direction.value;layout();if(dir)direction.value=dir;
        raster();
        if(nextMode||!dirty)fill(getSelected());
        redraw();
        return layer.available;
      },
      clearForWatch(){
        if(one){saveStep();one=null;fill(null);redraw();}
        mark=null;draw();
      },
      mark(p){if(valid(p)){mark=copy(p);draw();}},
      pickDrop(drops,index){
        const picks=[],seen=new Set();
        for(const r of drops){
          if(!Array.isArray(r)||r.length!==3||!r.every(Number.isInteger)||r[2]<1)continue;
          const pt={col:r[0],row:r[1]};
          if(!valid(pt)||at(pt)==='?')continue;
          let best=null,dist=Infinity;
          for(let dx=-6;dx<=6;dx++)for(let dy=-6;dy<=6;dy++){
            const p={col:pt.col+dx,row:pt.row+dy},d=dx*dx+dy*dy;
            if(d<=36&&d<dist&&at(p)==='+'){best=p;dist=d;}
          }
          if(best&&!seen.has(key(best))){picks.push([best,pt,r[2]]);seen.add(key(best));}
        }
        if(!picks.length){this.clearForWatch();return '';}
        const n=index%picks.length,[land,pt,count]=picks[n];
        adjust(land);mark=pt;locate(pt);
        return '掉落点 '+(n+1)+' / '+picks.length+' · 蓝圈 '+display(pt)+' 有 '+count+' 件候选 · 落点 '+display(land)+'。再点「找掉落物」切换。';
      },
      remaining(rest){
        if(!many())return;
        trail=[];free=rest.map(copy);focus=free.length?0:-1;
        one=anchor=null;shape='free';layout();activate();
      },
      locate(p){if(valid(p))locate(p);},state:snapshot, destroy(){observer.disconnect();if(pending)cancelAnimationFrame(pending);}
    };
  }
  function form(){
    return '<div class="cm-layout">'+
      '<aside class="cm-side">'+
        '<div class="cm-title"><b>生物目录</b><span id="cm-total" class="mono"></span></div>'+
        '<input id="animal-search" type="search" placeholder="搜索名称或 ID" aria-label="搜索生物名称或 ID" autocomplete="off">'+
        '<div class="cm-filter"><select id="animal-group" aria-label="生物类别"><option value="">全部类别</option>'+
           Object.entries(labels).map(([id,name])=>'<option value="'+id+'">'+name+'</option>').join('')+
        '</select><label><input id="animal-ready" type="checkbox" checked>仅可选</label></div>'+
        '<div id="animal-species" role="group" aria-label="选择生物"></div>'+
        '<p class="help" id="cm-tip"></p>'+
      '</aside>'+
      '<section class="cm-main">'+
        '<div class="cm-spec"><div><h3 id="cm-name"></h3><p id="cm-id" class="mono"></p></div>'+
        '<div class="cm-tabs"><button type="button" data-animal-mode="one" aria-pressed="true">单只</button>'+
        '<button type="button" data-animal-mode="many" aria-pressed="false">批量</button></div></div>'+
        '<div class="cm-condition"><span id="cm-environment"></span><span id="cm-rule"></span></div>'+
        '<div id="cm-editor"></div>'+
        '<div id="animal-receipt" role="status" aria-live="polite" hidden></div>'+
      '</section></div>';
  }
  function mount({dialog,map,invoke,owner,current,notify,onBusy,onDone,onDedicated,resume}) {
    const q=s=>dialog.querySelector(s);
    const catalog=map.catalog;
    if(!Array.isArray(catalog)||!catalog.length)throw Error('读取生物目录失败，请刷新当前世界。');
    const list=q('#animal-species'), editor=q('#cm-editor');
    const ready=q('#animal-ready'),group=q('#animal-group'),search=q('#animal-search'),receipt=q('#animal-receipt');
    const keep=sameView(resume,owner,map)?resume:null;
    // Display all associated forms, but only submit the exact parent ID.
    // The server never accepts an orphan tail or an unattached werewolf.
    const indexById=new Map(catalog.map(v=>[v.id,v]));
    function parentFor(c){
      if(c.enabled)return null;
      if(c.id==='hero_werewolf'){
        const hero=indexById.get('hero_skjall');
        return hero?.hero?.statue==='hero_werewolf_statue'&&hero.single_only?hero:null;
      }
      if(c.id==='ww_shield_beetle_tail'){
        const head=indexById.get('ww_shield_beetle');
        return head?.single_only&&head.policy==='event'?head:null;
      }
      return null;
    }
    let activeRow=indexById.get(keep?.idSelected)||catalog.find(v=>v.enabled)||catalog[0];
    let selected=parentFor(activeRow)||activeRow;
    function chooseRow(c){activeRow=c;selected=parentFor(c)||c;}
    const wolfNote='选择沃尔夫雕像的落点。原英雄从主门到达，进入攻击任务时变身，脱战后逐渐恢复。';
    const shieldNote='在此处放置持盾者。尾部由本体创建，两侧可能破坏方块，请留出空地。';
    const linkedTag=c=>!c.enabled&&existingShaman(c)?'定位':parentFor(c)?(c.id==='hero_werewolf'?'变身':'随本体'):'';
    const inspectHero=c=>!!(c.hero?.site||c.hero?.location);
    let mode=keep?.mode==='many'?'many':'one',planner=null,revision=0,waiting=false;
    const host=element('div','cm-planner');host.id='cm-placement';
    let committing=false,stop=false,ticket=null,visible=60,jobId=0;
    const selectors=[q('.cm-side'),q('.cm-tabs'),editor];
    let emptyFilter=false,sphinx=null;
    const managed=c=>c.id==='scorpio_sphinx'&&!!c.sphinx;
    const selectable=c=>c.enabled||!!existingShaman(c)||managed(c)||inspectHero(c)||dedicated(c)?.type==='dwarf'||
      !!(parentFor(c)?.enabled||inspectHero(parentFor(c)||{}));
    function endSphinx(){
      sphinx?.destroy();sphinx=null;
      q('.cm-tabs').hidden=false;
      delete dialog.dataset.sphinx;
    }
    const titleFor=c=>dedicatedNames[c.id]||c.name||c.id;
    const options=[...dialog.querySelectorAll('[data-animal-mode]')];
    dialog.classList.add('entity-place-dialog','cm-dialog');
    function match(){
      const term=search.value.trim().toLowerCase();
      return catalog.filter(c=>(!group.value||c.kind===group.value) &&
        [c.name,titleFor(c),c.id,c.source,labels[c.kind],c.hero?.statue].some(v=>String(v||'').toLowerCase().includes(term)))
        .sort((a,b)=>Number(selectable(b))-Number(selectable(a)) ||
          Number(b.id===term||b.name===term)-Number(a.id===term||a.name===term) ||
          Number(b.listed_here===true)-Number(a.listed_here===true));
    }
    function drawList(reset=true){
      if(reset)visible=60;
      const all=match(), filtered=ready.checked?all.filter(selectable):all;
      const top=reset?0:list.scrollTop;
      list.replaceChildren();
      q('#cm-total').textContent=catalog.filter(v=>v.enabled).length+' / '+catalog.length+' 可生成';
      const guests=filtered.filter(v=>v.enabled&&v.cross_world).length;
      const pending=filtered.filter(v=>v.enabled&&!v.cross_world&&v.listed_here===false).length;
      const tip=q('#cm-tip');
      tip.textContent='匹配 '+filtered.length+' 项'+(guests?' · '+guests+' 项跨世界':pending?' · '+pending+' 项待核实':ready.checked?' · 取消「仅可选」查看全部':' · 点击条目查看条件');
      tip.title=guests?'跨世界会按所选物种创建。一次仅处理一只，完成即恢复本局的生物设置。':pending?'待核实的生物有本地定义，尚未在本局生物表或活动名单中确认。':'';
      for(const c of filtered.slice(0,visible)){
        const btn=element('button','cm-option');btn.type='button';
        btn.dataset.cross=String(!!c.cross_world);btn.dataset.species=c.id;btn.dataset.kind=c.kind;btn.dataset.inactive=String(!selectable(c));
        btn.setAttribute('aria-pressed',String(c.id===activeRow.id));btn.title=titleFor(c)+' · '+c.id+(c.reason?' · '+c.reason:'');
        const words=element('span','cm-label');words.append(element('b','',titleFor(c)),element('small','mono',c.id));
        const status=(c.area&&!c.enabled?'需核对':'')||(c.hero&&({ready:'招募',placed:'已放置',recruited:'已到达',broken:'已破损',uncertain:'待核对',unavailable:'受限'})[c.hero.state])||dedicated(c)?.tag||(c.world_limited?'其他世界':({event:'场景',colony:'虫群',dependent:'归属'}[c.policy]||'受限'));
        btn.append(element('span','cm-symbol',selectable(c)?({monster:'敌',boss:'首',animal:'兽',water:'水',hero:'英',pet:'宠',ally:'友',resident:'友'}[c.kind]||'·'):'—'),words,
           element('span','cm-amount',linkedTag(c)||(managed(c)?'管理':c.hero?status:c.cross_world?'跨世界':c.count?c.count+' 只':c.enabled?(c.listed_here===false?'待核实':''):status)));
        btn.onclick=()=>{
          if(committing||activeRow.id===c.id&&!emptyFilter)return;
          emptyFilter=false;
          chooseRow(c);drawList(false);renderEditor();
        };
        list.append(btn);
      }
      if(!filtered.length){
        const none=element('div','cm-empty',all.length?'有匹配项，当前不可直接生成。':'没有匹配的名称或 ID');
        if(all.length){
          const show=element('button','textbtn','查看 '+all.length+' 项及原因');
          show.type='button';show.onclick=()=>{ready.checked=false;filterChanged();};none.append(show);
        }
        list.append(none);
      }
      if(filtered.length>visible){
        const more=element('button','btn small','再显示 '+Math.min(60,filtered.length-visible)+' 项');
        more.type='button';more.onclick=()=>{visible+=60;drawList(false);};list.append(more);
      }
      list.scrollTop=top;
    }
    function reset(){
      clearTimeout(watchTimer);
      if(committing)return;
      sphinx?.cancel();
      if(waiting){jobId++;waiting=false;}
      revision++;ticket=null;receipt.hidden=true;receipt.replaceChildren();
      delete receipt.dataset.status;delete receipt.dataset.serial;delete receipt.dataset.completed;
    }
    function note(text,state='notice'){
      receipt.hidden=false;receipt.dataset.status=state;
      receipt.replaceChildren(element('span','cm-summary',text));
    }
    function receiptButton(text,action,id='',primary=false){
      const btn=element('button','btn'+(primary?' primary':''),text);
      btn.type='button';if(id)btn.id=id;btn.onclick=action;receipt.append(btn);return btn;
    }
    function updateMode(value){
      mode=value;dialog.dataset.placementMode=value;
      options.forEach(b=>b.setAttribute('aria-pressed',String(b.dataset.animalMode===value)));
    }
    function writeDescription(){
      const source=selected.mod?'模组':selected.source==='data/creatures.xml'?'原版':'DLC';
      q('#cm-id').textContent=selected.id+' · '+source+' · '+(map.fauna_name?map.fauna_name+' · ':'')+(selected.hero?'英雄招募 · '+(selected.hero.statue||statues.get(selected.id)||'等待核对'):'本局 '+selected.count+' 只');
    }

    // The statue receipt only confirms a site. Re-read the same world and the
    // same statue before reporting a worker. Never submit from this timer.
    let stageTimer=0;
    function watchArrival(expected,attempt=0) {
      clearTimeout(stageTimer);
      const stillHere=()=>dialog.isConnected&&current()&&!emptyFilter&&!committing&&selected.id===expected.id&&
        selected.hero?.state==='placed'&&selected.hero.site?.serial===expected.serial;
      if(!stillHere()||attempt>=7)return;
      stageTimer=setTimeout(async()=>{
        if(!stillHere())return;
        try{
          const next=await invoke('get_ground_animal_map',owner);
          if(!stillHere()||!next?.ok||next.pid!==owner.pid||next.world_session!==owner.world_session)return;
          const row=next.catalog?.find(c=>c.id===expected.id), hero=row?.hero;
          if(hero?.statue!==expected.statue||hero?.site?.serial!==expected.serial||
            !eq(hero.site,expected.site))return;
          if(hero.state==='recruited'&&Number.isSafeInteger(hero.resident_serial)&&hero.resident_serial>0){
            Object.assign(selected,row);
            drawList(false);renderEditor();
            const position=hero.location?' · 当前位置 '+display(hero.location):'';
            const ok=titleFor(row)+'已加入居民名单 #'+hero.resident_serial+position;
            note(ok,'verified');notify(ok);
            try{await onDone();}catch{}
            return;
          }
        }catch{}
        if(stillHere())watchArrival(expected,attempt+1);
      },attempt<4?2500:6000);
    }
    const helpers=Array.isArray(map.helpers)?map.helpers.slice():[];
    const shaman=id=>id==='altar_shaman'||id==='altar_shaman_mods';
    const existingShaman=c=>shaman(c.id)&&helpers.find(x=>shaman(x.id));
    let watchTimer,dropIndex=0;
    function impControls(){
      const button=(id,title,action)=>{
        const b=element('button','textbtn',title);
        b.id=id;b.type='button';b.onclick=action;q('.cm-history').prepend(b);
      };
      const present=helpers.filter(x=>x.id==='imp_cargo');
      if(present.length){
        let next=0;
        button('cm-watch','观察搬运'+(present.length>1?' × '+present.length:''),()=>{
          const actor=present[next++%present.length];
          planner.locate(actor);observe(actor.serial);
        });
      }
      button('cm-drops','找掉落物',async e=>{
        if(committing||waiting||!current())return;
        const btn=e.currentTarget;
        reset();const rev=revision;
        btn.disabled=true;
        try{
          const r=await invoke('read_imp_hauling',{...owner,serial:null,previous:null});
          if(rev!==revision||!btn.isConnected||!current())return;
          if(!r?.ok||r.pid!==owner.pid||r.world_session!==owner.world_session||!Array.isArray(r.drops))
            throw Error(r?.error||'请刷新地图后再找。');
          const found=planner.pickDrop(r.drops,dropIndex++);
          note(found||'未找到附近有合适落点的普通掉落物。请先检查地面资源或刷新地图。');
        }catch(err){if(rev===revision)note(String(err.message||err),'error');}
        finally{btn.disabled=false;}
      });
    }
    function observe(serial){
      if(committing||!current())return;
      reset();
      const rev=revision;
      planner.clearForWatch();
      let carried=null,history='',attempt=0;
      const active=()=>dialog.isConnected&&current()&&rev===revision&&!committing&&selected.id==='imp_cargo';
      async function poll(){
        if(!active())return;
        try{
          const r=await invoke('read_imp_hauling',{...owner,serial,previous:carried?.id??null});
          if(!active())return;
          if(!r?.ok||r.pid!==owner.pid||r.world_session!==owner.world_session||r.serial!==serial)
            throw Error(r?.error||'个体变化，请重新读取。');
          const item=r.item;
          if(r.local&&item?.loaded&&r.state==='carrying'){
            if(carried?.id!==item.id)carried=item;
          }else if(carried&&r.local&&r.state==='idle'&&item?.id===carried.id&&!item.loaded){
            history=carried.name+' 不再携带 · 库存 '+carried.qty+' → '+item.qty+'（全局变化）';
            carried=null;
          }
          const state=r.local?({trade:'正在处理交易货物',idle:'已登记，等待拾取',assigned:'已接任务',carrying:'正在搬运 '+(item?.name||''),finished:'本轮结束'})[r.state]||'等待核对':
            r.local===false?'尚未进入拾取名单':'暂时无法核对拾取名单';
          planner.mark(r);
          const end=++attempt>=75;
          receipt.querySelector('.cm-summary').textContent='#'+serial+' '+display(r)+' · '+state+(history?' · '+history:'')+(end?' · 观察结束':'');
          if(!end)watchTimer=setTimeout(poll,1200);
        }catch(err){
          if(active()){note(String(err.message||err),'error');receiptButton('返回选点',reset);}
        }
      }
      note('正在读取 #'+serial+' 的搬运状态…');
      receiptButton('停止观察',reset,'cm-stop-watch');
      poll();
    }
    function showHeroMap(c) {
      const hero=c.hero;
      editor.replaceChildren(host);
      planner??=makePlanner(host,map,owner,reset,plan,keep?.draft);
      planner.update('one',c);
      const bar=element('div','cm-hero-bar');
      const add=(label,pt,action)=>{
        if(!pt)return;
        const button=element('button','btn small',label);
        button.type='button';button.onclick=action;bar.append(button);
      };
      add('雕像 '+(hero.site?display(hero.site):''),hero.site,()=>planner.locate(hero.site));
      add((hero.marker||'英雄')+' '+(hero.location?display(hero.location):''),hero.location,()=>planner.locate(hero.location));
      add('重新核对',true,()=>refresh.click());
      host.prepend(bar);
      q('#cm-environment').textContent=hero.marker?'已有萨满 · 仅定位':hero.state==='recruited'?'已加入居民名单':hero.state==='broken'?'雕像已损坏':'雕像招募';
      q('#cm-rule').textContent=hero.message+(c.id==='hero_skjall'?' 进入攻击任务时变身，脱战后恢复。':'');
      if(hero.site?.serial&&hero.state==='placed')watchArrival({id:c.id,statue:hero.statue,serial:hero.site.serial,site:hero.site});
    }

    function renderEditor(){
      clearTimeout(stageTimer);endSphinx();reset();
      updateMode(selected.single_only?'one':mode);
      const name=q('#cm-name');
      name.textContent=activeRow===selected?titleFor(selected):titleFor(activeRow);
      if(activeRow!==selected)name.append(element('span','cm-kind cm-realm',activeRow.id==='hero_werewolf'?'通过英雄招募':'通过持盾者生成'));
      const badge=element('span','cm-kind',labels[selected.kind]||'其他');
      badge.dataset.kind=selected.kind;name.append(badge);
      if(selected.area&&selected.cross_world)name.append(element('span','cm-kind cm-realm','跨世界'));
      writeDescription();
      const route=dedicated(selected);
      q('#cm-shaman')?.remove();q('#cm-drops')?.remove();q('#cm-watch')?.remove();q('#cm-ship')?.remove();
      dialog.dataset.encounter=String(!!selected.area);
      const tentative=selected.enabled&&!selected.cross_world&&selected.listed_here===false&&selected.count===0;
      q('#cm-rule').textContent=!selected.enabled?(route?'请使用专属入口':selected.world_limited?'当前世界未启用':'仅供查阅'):selected.cross_world?
        '跨世界生成 · 不改变日常刷新规则。':tentative?
        (map.fauna_name?'本局生物表未列出，建议先试一只。':'未核实本局生物表，建议先试一只。'):selected.policy==='fortress'?
        (selected.id.startsWith('dwarf_peasant')?'场景平民，不计入玩家矮人名单。':'要塞友军，不计入玩家矮人名单。'):
        selected.kind==='monster'?'怪物可能攻击居民，生成后无法撤销。':'生成后会自行移动，无法撤销。';
      q('#cm-rule').classList.toggle('cm-warn',selected.cross_world||tentative||selected.enabled&&['monster','boss'].includes(selected.kind));
      if(selected.hero)q('#cm-rule').textContent=selected.enabled?'点击选雕像位置，英雄从主门到达。':'英雄招募';
      else if(selected.notice)q('#cm-rule').textContent=selected.notice;
      if(activeRow!==selected)q('#cm-rule').textContent=activeRow.id==='hero_werewolf'?wolfNote:shieldNote;
      if(selected.id==='hero_skjall'&&selected.enabled)q('#cm-rule').textContent=wolfNote;
      options.forEach(b=>{
        b.disabled=!selected.enabled||!!selected.single_only&&b.dataset.animalMode==='many';
        b.title=selected.single_only&&b.dataset.animalMode==='many'?'这类生物只能单次操作':'';
      });
      if(managed(selected)){
        const target=selected.sphinx;
        dialog.dataset.sphinx='true';q('.cm-tabs').hidden=true;
        q('#cm-id').textContent='#'+target.serial+' · '+display(target)+' · '+(map.fauna_name||'当前世界');
        q('#cm-environment').textContent='当前个体';
        q('#cm-rule').textContent='正在核对本体…';
        sphinx=window.CTWSphinx.mount({
          editor,dialog,map,owner,target,invoke,current,notify,onDone,note,receiptButton,reset,
          terrainFor:profile=>speciesMap(map,profile).terrain,
          busy:()=>committing,
          lock(){
            if(committing||!current())return false;
            committing=true;onBusy(true);selectors.forEach(v=>v.inert=true);return true;
          },
          unlock:releaseEditor,
          async sendSupport(choice){
            ticket={...choice,support:target.serial,rev:revision};
            await apply(ticket);
          }
        });
        return;
      }
      if(!selected.enabled){
        q('#cm-environment').textContent=selected.area?'场地或事件限制':selected.hero?'英雄雕像':route?(route.type==='dwarf'?'玩家居民':route.type==='statue'?'英雄招募':'宠物归属'):selected.world_limited?'其他世界':'暂时无法独立生成';
        const occupant=existingShaman(selected);
        if(occupant){
          showHeroMap({...selected,area:null,habitat:'',hero:{location:occupant,marker:'萨满',
            message:'已有 '+(indexById.get(occupant.id)?.name||occupant.id)+' #'+occupant.serial+'。'+(selected.reason||'请刷新地图。')}});
          planner.locate(occupant);return;
        }
        if(selected.hero&&(selected.hero.site||selected.hero.location)&&map.hero_terrain){showHeroMap(selected);return;}
        const box=element('div','cm-reason');
        box.append(element('b','',route?route.text:selected.reason||'当前世界不可用'));
        const linked=catalog.find(v=>v.id===related.get(selected.id));
        if(linked){
          const link=element('button','btn soft','查看「'+titleFor(linked)+'」');
          link.type='button';link.id='cm-related';
          link.onclick=()=>{
            if(committing||!current()||!box.isConnected)return;
            ready.checked=false;search.value='';group.value=linked.kind;group.dataset.previous=group.value;
            chooseRow(linked);emptyFilter=false;drawList();renderEditor();
            list.querySelector('[aria-pressed=true]')?.scrollIntoView({block:'nearest'});
          };
          box.append(link);
        }
        if(selected.id==='pirate_boss'){
          const link=element('button','btn soft','预览海盗船结构');
          link.type='button';link.id='cm-ship';link.dataset.structureGenerate='creature-ship';
          box.append(link,element('small','help','打开整船的地图预览，不会直接放置。'));
        }
        if(route&&onDedicated){
          const link=element('button','btn soft',route.label);
          link.type='button';link.id='cm-open-dedicated';
          link.onclick=()=>{
            if(committing||!dialog.isConnected||!current()||!box.isConnected)return;
            reset();onDedicated(route);
          };
          box.append(link);
          if(route.type==='statue')box.append(element('span','help','只定位物品，不会修改库存或消耗材料。'));
        }
        if(selected.hero){
          const check=element('button','btn soft','重新核对居民和雕像');
          check.type='button';check.onclick=()=>refresh.click();box.append(check);
        }else box.append(element('code','mono',route?.type==='statue'?route.key:selected.source));
        editor.replaceChildren(box);return;
      }
      if(!editor.contains(host))editor.replaceChildren(host);
      planner??=makePlanner(host,map,owner,reset,plan,keep?.draft);
      const available=planner.update(mode,selected);
      const zone=selected.area;
      const floor=zone?((selected.habitat==='worm'?'通道 ':'净空 ')+(2*zone[0]+1)+' × '+(zone[1]+zone[2]+1)):
        selected.hero?'雕像 1 × 2 格':selected.habitat==='cave'?'深层洞穴':selected.water?'连续深水':(selected.wide?'宽 3 格 · ':'')+'净空 '+selected.height+' 格';
      if(selected.id==='imp_cargo')impControls();
      if(existingShaman(selected)){
        q('#cm-rule').textContent='场上已有另一种萨满。仅限无祭坛时单只放置，可能挖掘或攻击。';
        const locate=element('button','textbtn','定位另一只萨满');
        locate.type='button';locate.id='cm-shaman';
        locate.onclick=()=>{const pt=existingShaman(selected);if(pt){planner.locate(pt);planner.mark(pt);}};
        q('.cm-history').prepend(locate);
      }
      q('#cm-environment').textContent=floor+' · '+available+' 格可选';
      if(selected.id==='pirate_boss'){
        const link=element('button','textbtn','预览整船');
        link.type='button';link.id='cm-ship';link.dataset.structureGenerate='creature-ship';
        link.title='切换到结构预览，不会直接生成船只或船长';
        q('.cm-history').prepend(link);
      }
    }
    async function plan(points){
      if(committing||waiting||emptyFilter||!points.length||!selected.enabled)return;
      if(selected.single_only&&points.length!==1)return note('这一类只支持单个落点。','error');
      if(!current())return note('世界已变化，请关闭后重新打开选点地图。','error');
      reset();waiting=true;
      const rev=revision, task=++jobId, id=selected.id, name=titleFor(selected);
      const request={...owner,species:id,target:copy(points[0])};
      if(points.length>1)request.points=points.map(copy);
      note('正在核对 '+name+' 的 '+points.length+' 个落点…');
      try{
        const response=await invoke('preview_ground_animal',request);
        if(!dialog.isConnected||revision!==rev||task!==jobId)return;
        if(!current()||!response?.ok||!Number.isSafeInteger(response.ticket)||response.species!==id||
           !eq(response,points[0])||!Array.isArray(response.points)||response.points.length!==points.length||
           !points.every((p,i)=>p.col===response.points[i]?.[0]&&p.row===response.points[i]?.[1]))
          throw Error(response?.error||'落点核对信息不完整，请刷新地图。');
        if(!!response.cross_world!==!!selected.cross_world)
          throw Error('本局生物配置已变化，请重新读取后选点。');
        const coords=pointLabel(points);
        if(selected.hero){
          if(response.mode!=='statue'||response.statue!==selected.hero.statue||!response.signature||
            response.pid!==owner.pid||response.world_session!==owner.world_session)throw Error('英雄或雕像定义已变化，请重新读取。');
          const decision={species:id,name,points:points.map(copy),ticket:response.ticket,rev,statue:response.statue,signature:response.signature};
          ticket=decision;
          note('在 '+coords+' 放置 1 座'+name+'雕像。'+(id==='hero_skjall'?'招募本体，战斗时变身。':'')+'仅本次允许放置，不消耗库存。招募由游戏处理，无法撤销。','ready');
          receiptButton('返回调整',reset,'animal-back');
          receiptButton('放置雕像并招募',()=>applyHero(decision),'animal-submit',true);
          return;
        }
        if(response.mode==='statue')throw Error('放置方式已变化，请重新读取。');
        const proximity=(response.nearby?.gate?'靠近主门。':'')+(response.nearby?.actors?'附近有 '+response.nearby.actors+' 个生物。':'');
        const family=response.caution||selected.notice|| (selected.policy==='fortress'?'不占用玩家矮人名额。':selected.kind==='monster'?'可能攻击居民。':'');
        const uncertain=response.cross_world?'跨世界，按所选物种生成。':selected.listed_here===false&&response.before===0?'本局未核实此物种。':'';
        const shamanWarning=existingShaman(selected)?'场上已有另一种萨满。':'';
        const label=selected.area?
          name+' '+coords+' · '+(response.cross_world?'跨世界单只。':'单只。')+proximity+shamanWarning+family+'请先备份，生成后无法撤销。':
          name+' · '+coords+'，当前有 '+response.before+' 只。'+proximity+family+uncertain+'确认后不可撤销。';
        note(label,'ready');
        const decision={species:id,name,points:points.map(copy),ticket:response.ticket,rev,body:!!selected.area};
        ticket=decision;
        receiptButton('返回调整',()=>{reset();q('[data-review]')?.focus({preventScroll:true});},'animal-back');
        receiptButton('生成 '+points.length+' 只'+name,()=>apply(decision),'animal-submit',true);
      }catch(e){
        if(dialog.isConnected&&revision===rev&&task===jobId)note(String(e?.message||e),'error');
      }finally{if(task===jobId)waiting=false;}
    }
    function releaseEditor(){
      // Retire every old confirmation before enabling input, even after a
      // partial batch or an inconclusive receipt. No implicit repeat on focus.
      committing=false;ticket=null;revision++;
      selectors.forEach(v=>v.inert=false);
      onBusy(false);
    }
    function receiptMatches(r,choice,index,seen){
      const p=choice.points[index];
      return r?.ok===true&&r.state==='verified'&&r.generated===1&&r.species===choice.species&&eq(r,p)&&
        r.pid===owner.pid&&r.world_session===owner.world_session&&r.completed===index+1&&r.total===choice.points.length&&
        Number.isSafeInteger(r.serial)&&r.serial>0&&!seen.has(r.serial);
    }

    async function applyHero(choice) {
      if(committing||ticket!==choice||choice.rev!==revision||!dialog.isConnected)return;
      if(!current()||selected.id!==choice.species||choice.points.length!==1)return reset();
      ticket=null;committing=true;onBusy(true);
      selectors.forEach(v=>v.inert=true);
      const target=choice.points[0], id=choice.species;
      let enabledHere=false,sent=false,uncertain=false,placed=false,message='',problem='',statueSerial=null;
      const validMap=r=>r?.ok===true&&r.pid===owner.pid&&r.world_session===owner.world_session&&r.signature===choice.signature;
      note('正在核对雕像位置和本局居民…','pending');
      try{
        const data=await invoke('map_scan',{});
        if(!validMap(data)||!current()||!dialog.isConnected)throw Error('当前世界已变化，请重新读取。');
        if(data.write_enabled!==true){
          const consent=await invoke('set_map_write_enabled',{enabled:true,expected_pid:owner.pid,
             expected_signature:choice.signature,expected_world_session:owner.world_session});
          enabledHere=consent?.write_enabled===true;
          if(!enabledHere||!validMap(consent))throw Error(consent?.error||'本次未能开启地图编辑。');
        }
        if(!current()||!dialog.isConnected)throw Error('窗口已关闭或世界已变化，未提交。');
        sent=true;
        note('正在放置雕像 '+display(target)+'，请稍候…','pending');
        const r=await invoke('spawn_ground_animal',{...owner,species:id,target,ticket:choice.ticket});
        if(!r?.ok||r.state!=='statue_verified'||r.species!==id||r.statue!==choice.statue||
          !eq(target,r)||r.pid!==owner.pid||r.world_session!==owner.world_session||
          !Number.isSafeInteger(r.statue_serial)||r.statue_serial<1||r.statue_serial>=4294967295){
          if(r?.submitted===false)sent=false;
          throw Error(r?.error||'尚未确认雕像和位置。');
        }
        placed=true;statueSerial=r.statue_serial;
        message='雕像已放在 '+display(target)+'。请让游戏继续运行，英雄将由主门招募。';
      }catch(e){
        uncertain=sent;message=String(e?.message||e);
        if(uncertain&&!/勿重复/.test(message))message+=' 请先核对游戏，勿重复放置。';
      }finally{
        if(enabledHere){
          try{
            const r=await invoke('set_map_write_enabled',{enabled:false});
            if(!r?.ok||r.write_enabled!==false)problem=' 请检查地图编辑开关。';
          }catch{problem=' 请检查地图编辑开关。';}
        }
        releaseEditor();
        if(dialog.isConnected){
          if(placed||uncertain){
            selected.enabled=false;
            selected.hero={...selected.hero,state:placed?'placed':'uncertain',message,site:{...target,serial:statueSerial}};
            selected.reason=message;
            ready.checked=false;
            drawList(false);renderEditor();
          }
          note(message+problem,placed?'verified':'error');
          if(placed||uncertain){
            if(!editor.querySelector('.cm-hero-bar'))receiptButton('核对英雄到达',()=>refresh.click(),'hero-recheck',true);
            receiptButton('关闭',()=>dialog.querySelector('[data-action="close-dialog"]')?.click(),'animal-dismiss');
          }
        }
        notify(message+problem);
        if(sent)try{await onDone();}catch{if(dialog.isConnected)notify('居民名单刷新失败，请重新读取。');}
      }
    }
    async function apply(choice){
      if(committing||!dialog.isConnected||ticket!==choice||choice.rev!==revision)return;
      if(!current()||(choice.support?selected.sphinx?.serial!==choice.support:selected.id!==choice.species)){
        reset();return note('物种或世界已变化，请重新核对。','error');
      }
      ticket=null;committing=true;stop=false;onBusy(true);
      selectors.forEach(v=>v.inert=true);
      const done=[],seen=new Set(),total=choice.points.length;
      let stage='verified',issue='',uncertain=false,attempted=0;
      try {
        for(let i=0;i<total;i++){
          if(stop||!dialog.isConnected||!current()){
            stage='stopped';issue=stop?'已停止后续点位。':'窗口或世界已变化，后续点位未提交。';break;
          }
          const p=choice.points[i];
          note('正在生成 '+choice.name+' · 第 '+(i+1)+' / '+total+' 只 '+display(p),'pending');
          if(i+1<total){
            const halt=receiptButton('停止后续',()=>{stop=true;halt.disabled=true;halt.textContent='正在停止…';},'animal-stop');
          }
          const request={...owner,species:choice.species,target:p,ticket:choice.ticket};
          if(total>1)request.index=i;
          attempted++;
          let r;
          try{r=await invoke('spawn_ground_animal',request);}
          catch(e){uncertain=true;throw e;}
          if(!receiptMatches(r,choice,i,seen)){
            uncertain=r?.submitted!==false;
            throw Error(r?.error||'物种、编号或出生点未能核实');
          }
          seen.add(r.serial);done.push({p,serial:r.serial,after:r.after,tail:r.nearby_tail});
          if(i+1<total)await new Promise(resolve=>setTimeout(resolve,110));
        }
      } catch(e) {
        stage='error';issue=String(e?.message||e);
        if(uncertain&&!/勿重复|避免重复|不会自动重试|不要重试|请勿重试/.test(issue))issue+=' 请核对游戏，勿重复提交。';
      } finally {
        const pending=total-done.length-(uncertain?1:0);
        const exact=total===1&&done.length===1;
        const summary=exact?(choice.body?'已核实本体 · ':'已生成 1 只')+choice.name+' #'+done[0].serial+' · 出生格 '+display(done[0].p)+
            (choice.species==='ww_shield_beetle'?(Number.isSafeInteger(done[0].tail)&&done[0].tail>0?
              ' · 附近出现新尾部 #'+done[0].tail:' · 尾部暂未核实，请先查看游戏。'):
             choice.species==='imp_cargo'?' · 未绑定货单，可观察自动拾取。':''):
          choice.name+' · 已确认 '+done.length+' / '+total+(uncertain?' · 第 '+attempted+' 点未确认':'')+
          (pending?' · '+pending+' 点未提交':'')+(issue?'。'+issue:'');
        releaseEditor();
        if(dialog.isConnected){
          // On interruption remove issued and uncertain steps from the draft.
          // Never silently queue them a second time. Keep the camera and layout
          // on complete success for the next explicit review.
          if(!choice.support&&total>1&&(stop||stage!=='verified')&&(done.length||uncertain)){
            planner?.remaining(choice.points.slice(done.length+(uncertain?1:0)));
          }
          const after=done.at(-1)?.after;
          if(choice.support&&done.length){
            const escort=catalog.find(p=>p.id===choice.species);
            if(escort&&Number.isSafeInteger(after)&&after>=0){escort.count=after;drawList(false);}
          }
          if(!emptyFilter&&selected.id===choice.species&&Number.isSafeInteger(after)&&after>=0){
            selected.count=after;
            if(after>0&&!selected.cross_world)selected.listed_here=true;
            writeDescription();drawList(false);
          }
          note(summary,stage);
          receipt.dataset.completed=String(done.length);
          if(exact)receipt.dataset.serial=String(done[0].serial);
          if(done.length||uncertain){
            if(exact&&choice.species==='imp_cargo'){
              const actor={...done[0].p,id:choice.species,serial:done[0].serial};
              if(!helpers.some(h=>h.serial===actor.serial))helpers.push(actor);
              q('#cm-drops')?.remove();q('#cm-watch')?.remove();impControls();
              receiptButton('观察搬运',()=>observe(actor.serial),'cm-follow',true);
            }
            if(exact&&choice.species==='scorpio_sphinx'){
              const sphinxTarget={...done[0].p,serial:done[0].serial};
              receiptButton('管理斯芬克斯',()=>onDone({pid:owner.pid,id:owner.world_session,sphinxTarget}),'animal-sphinx',true);
            }else if(choice.body)receiptButton('刷新场景',()=>refresh.click(),'animal-site-refresh');
            if(choice.species!=='scorpio_sphinx'&&!choice.support)receiptButton('继续选点',()=>{reset();q('[data-placement-map]')?.focus({preventScroll:true});},'animal-continue');
            receiptButton('关闭',()=>dialog.querySelector('[data-action="close-dialog"]')?.click(),'animal-dismiss');
            if(total>1){
              const details=element('details','cm-results');details.append(element('summary','','查看每个落点'));
              choice.points.forEach((p,i)=>{
                const state=done[i]?'已生成 #'+done[i].serial:uncertain&&i===attempted-1?'未确认':'未提交';
                details.append(element('div','mono',(i+1)+' · '+display(p)+' · '+state));
              });
              receipt.append(details);
            }
          }
        }
        notify(summary);
        try{await onDone();}catch{if(dialog.isConnected)notify('生物名单刷新失败，可点击「重新读取」更新。');}
      }
    }
    const watcher=new MutationObserver(()=>{
      if(dialog.isConnected)return;
      clearTimeout(watchTimer);
      clearTimeout(stageTimer);sphinx?.destroy();stop=true;planner?.destroy?.();watcher.disconnect();
    });
    watcher.observe(document.getElementById('overlay-root')||document.body,{childList:true,subtree:true});
    function filterChanged(){
      if(committing)return;
      const choices=match().filter(c=>!ready.checked||selectable(c));
      if(!choices.length){
        endSphinx();reset();emptyFilter=true;
        q('#cm-name').textContent='没有匹配的生物';q('#cm-id').textContent='请更改分类或搜索条件';
        q('#cm-rule').textContent='';q('#cm-environment').textContent='没有可提交的落点';
        options.forEach(b=>b.disabled=true);
        editor.replaceChildren(element('div','cm-reason','更改筛选条件，或取消「仅可选」查看限制原因。'));
      }else if(emptyFilter||!choices.some(c=>c.id===activeRow.id)){
        emptyFilter=false;chooseRow(choices[0]);renderEditor();
      }else reset();
      drawList();
    }
    search.oninput=filterChanged;
    let beforeHeroes=ready.checked;
    group.onchange=()=>{
      if(group.value==='hero'){
        beforeHeroes=ready.checked;ready.checked=false;
      }else if(group.dataset.previous==='hero')ready.checked=beforeHeroes;
      group.dataset.previous=group.value;
      filterChanged();
    };
    ready.onchange=filterChanged;
    options.forEach(b=>b.onclick=()=>{if(!committing&&mode!==b.dataset.animalMode){updateMode(b.dataset.animalMode);renderEditor();}});
    const refresh=element('button','textbtn','重新读取');
    refresh.type='button';refresh.id='cm-reload';
    refresh.onclick=()=>{
      if(committing)return;
      reset();
      onDone({pid:owner.pid,id:owner.world_session,width:map.width,height:map.height,
        mode,idSelected:activeRow.id,draft:planner?.state(),term:search.value,group:group.value,ready:ready.checked});
    };
    q('.cm-title').append(refresh);
    if(keep){search.value=keep.term;group.value=keep.group;ready.checked=keep.ready&&selectable(activeRow);}
    if(!catalog.some(selectable))ready.checked=false;
    drawList();renderEditor();
    if(keep)filterChanged();
  }
  return Object.freeze({form,mount});
})();
