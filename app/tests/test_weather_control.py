"""Weather panel integration. In-memory bridge only, no real weather requests."""
import json
import unittest
from playwright.sync_api import sync_playwright,expect
from test_live_data import APP, CHROME, INIT, fixtures

OWNER=dict(pid=123,world_session='b'*64)

def data():
    f=fixtures()
    f['connection_status'].update(**OWNER,build=27594712,writable=True,read_only_build=27594712)
    f['map_scan'].update(OWNER)
    m=f['map_scan']
    f['read_weather_control']=dict(**OWNER,ok=True,build=27594712,sequence=0,width=m['width'],height=m['height'],lightning=0,
       weather=dict(kind='clear',level=0,forced=0,climate=1,region='usual_medium',timer=146.58,phase=0.2))
    return f

HOOK="""
(()=>{
 const prior=__TAURI__.core.invoke;
 __TAURI__.core.invoke=(k,a)=>{
   const s=__F.read_weather_control;
   if (k==='start_weather_control'){
     if(window.replyError)__F[k]={ok:false,error:window.replyError};
     else{
       const id=++s.sequence;
       s.task={id,title:'天气任务',pid:s.pid,world_session:s.world_session,plan:a.plan,
         running:true,stopping:false,failed:false,elapsed:0,remaining:a.plan.seconds||null,message:'测试运行'};
       __F[k]={ok:true,sequence:id,task:s.task};
     }
   }
   if (k==='stop_weather_control'){
     s.task.running=false;s.task.message='已解除临时设置';
     __F[k]={ok:true,sequence:s.sequence,task:s.task};
   }
   return prior(k,a)
 };
})();
"""

class WeatherPanel(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        pw=sync_playwright().start()
        cls.addClassCleanup(pw.stop)
        cls.browser=pw.chromium.launch(executable_path=CHROME,headless=True)
        cls.addClassCleanup(cls.browser.close)

    def setUp(self):
        p=self.page=self.browser.new_page(offline=True,viewport=dict(width=1280,height=760))
        self.addCleanup(p.close)
        self.errors=[]
        p.on("pageerror",lambda e:self.errors.append(str(e)))
        p.set_default_timeout(4200)
        p.add_init_script(INIT.replace('FIXTURE',json.dumps(data(),ensure_ascii=False))+HOOK)
        self.q=p.locator
        p.goto((APP/'dist/index.html').as_uri()+'?page=world&view=weather')
        expect(self.q('#wx-canvas')).to_be_visible()

    def tearDown(self):
        self.assertEqual(self.errors,[])
        self.assertEqual(self.page.evaluate('window.__CTW_ERRORS||[]'),[])

    def press(self,key,value):
        self.q(f'[data-wx-key="{key}"][data-val="{value}"]').click()
    def tab(self,key):
        self.q(f'[data-wx-tab="{key}"]').click()
    def actions(self,name='start_weather_control'):
        return self.page.evaluate("k=>__callArgs.filter(i=>i.name===k).map(i=>i.args)",name)
    def apply(self):
        self.q('#wx-apply').click()
        expect(self.q('#wx-stop')).to_be_visible()
        return self.actions()[-1]['plan']
    def stop(self):
        self.q('#wx-stop').click()
        expect(self.q('#wx-stop')).to_be_hidden()
    def refresh(self):
        self.page.evaluate('()=>CTWLive.refresh()')

    def test_live_status_refresh_reads_only(self):
        expect(self.q('#wx-state')).to_have_text('晴天')
        expect(self.q('#wx-clock')).to_have_text('02:27')
        self.page.evaluate("Object.assign(__F.read_weather_control.weather,{kind:'snow',climate:0,level:3,forced:3,phase:58.4})")
        self.q('#wx-refresh').click()
        expect(self.q('#wx-state')).to_have_text('大雪')
        expect(self.q('#wx-current-climate')).to_have_text('寒冷')
        expect(self.q('#wx-clock')).to_have_text('00:59')
        self.assertEqual(self.actions(),[])

    def test_sky_held_snow_survives_navigation_and_stops(self):
        self.press('sky','snow');self.press('level',3);self.press('style','time')
        self.q('#wx-seconds').fill('45')
        self.assertEqual(self.apply(),dict(kind='snow',level=3,seconds=45))
        expect(self.q('#wx-apply')).to_be_disabled()
        self.page.evaluate("navigate('world','rates')")
        self.page.evaluate("navigate('world','weather')")
        expect(self.q('#wx-stop')).to_be_visible()
        expect(self.q('#wx-seconds')).to_have_value('45')
        self.assertEqual(len(self.actions()),1)
        self.stop()
        self.assertEqual(self.actions('stop_weather_control'),[dict(id=1)])

    def test_double_click_and_natural_reset(self):
        self.q('#wx-apply').evaluate('n=>{n.click();n.click()}')
        expect(self.q('#wx-stop')).to_be_visible()
        self.assertEqual(self.actions(),[dict(**OWNER,sequence=0,plan=dict(kind='rain',level=2,seconds=None),confirmed=False)])
        self.stop()
        self.q('#wx-natural').click()
        expect(self.q('#wx-stop')).to_be_visible()
        self.assertEqual(self.actions()[-1]['plan'],dict(kind='natural'))

    def test_sunclimate_and_explicit_release(self):
        self.press('sky','sunny')
        self.assertEqual(self.apply(),dict(kind='clear'));self.stop()
        self.press('style','lock')
        self.assertEqual(self.apply(),dict(kind='sunny',seconds=0));self.stop()
        self.tab('climate');self.press('climate',2);self.press('climateStyle','lock')
        self.assertEqual(self.apply(),dict(kind='climate',climate=2,weather=0,seconds=0));self.stop()
        self.press('climateMode','only')
        self.assertEqual(self.apply(),dict(kind='climate',climate=2,seconds=0));self.stop()
        self.assertEqual([a['sequence'] for a in self.actions()],[0,1,2,3])

    def test_linked_climate_has_actual_weather_and_manual_mode(self):
        self.tab('climate')
        self.press('level',3)
        expect(self.q('#wx-apply')).to_contain_text('大雪')
        self.q('#wx-seconds').fill('10')
        self.assertEqual(self.apply(),dict(kind='climate',climate=0,seconds=10,weather=3));self.stop()
        self.press('climate',1);self.press('level',1)
        expect(self.q('#wx-apply')).to_contain_text('小雨')
        self.assertEqual(self.apply(),dict(kind='climate',climate=1,seconds=10,weather=1));self.stop()
        self.press('climateMode','only')
        expect(self.q('#wx-rule')).to_contain_text('不会立即')
        self.assertEqual(self.apply(),dict(kind='climate',climate=1,seconds=10))

    def test_linked_mode_respects_other_weather_locks(self):
        self.page.evaluate('Object.assign(__F.read_weather_control.weather,{forced:1})')
        self.q('#wx-refresh').click()
        self.tab('climate')
        expect(self.q('#wx-apply')).to_be_disabled()
        expect(self.q('#wx-rule')).to_contain_text('强度覆盖')
        self.press('climateMode','only')
        expect(self.q('#wx-apply')).to_be_enabled()
        self.assertEqual(self.actions(),[])

    def test_special_delay_confirm_and_single_count(self):
        self.tab('special');self.press('special','lightning')
        self.q('#wx-apply').click()
        expect(self.q('#wx-lead')).to_have_value('3')
        expect(self.q('.wx-confirm-coords')).to_contain_text('天空闪光')
        self.q('#wx-lead').select_option('5')
        self.q('#wx-confirm').click()
        expect(self.q('#wx-stop')).to_be_visible()
        self.assertEqual(self.actions()[0]['lead_seconds'],5)
        self.page.evaluate('Object.assign(__F.read_weather_control.task,{waiting:3,starting:true})')
        self.q('#wx-refresh').click()
        expect(self.q('#wx-remaining')).to_contain_text('3 秒')
        expect(self.q('#wx-stop')).to_have_text('取消触发')
        self.stop()
        self.assertEqual(len(self.actions()),1)
        self.assertEqual(len(self.actions('stop_weather_control')),1)

    def test_moving_snow_map_picks_speed_and_bounds(self):
        self.tab('band');self.press('band','snow');self.press('move','moving')
        canvas=self.q('#wx-canvas'); bounds=canvas.bounding_box()
        for k,value in [('start',30),('end',7)]:
            self.press('pick',k)
            canvas.click(position=dict(x=bounds['width']*(value+.5)/40,y=bounds['height']*.4))
        self.assertAlmostEqual(canvas.bounding_box()['width'],bounds['width'],delta=1)
        expect(self.q('#wx-col')).to_have_value('30')
        expect(self.q('#wx-end')).to_have_value('7')
        for k,v in [('end','30'),('speed','0'),('width','41'),('seconds','')]:
            n=self.q('#wx-'+k);prior=n.input_value();n.fill(v)
            expect(self.q('#wx-apply')).to_be_disabled()
            n.fill(prior)
        self.q('#wx-width').fill('10')
        self.q('#wx-speed').fill('1.5')
        self.q('#wx-zoom-in').click()
        self.assertNotEqual(self.q('#wx-zoom').inner_text(),'100%')
        self.assertEqual(self.apply(),dict(kind='band',snow=True,level=2,col=30,width=10,speed=-1.5,end_col=7,seconds=60))
        self.assertTrue(self.page.evaluate("!__calls.some(c=>c==='map_apply_selection')"))

    def test_hazards_only_after_confirmation_and_no_item_awards(self):
        self.tab('special')
        self.q('#wx-col').fill('18');self.q('#wx-row').fill('4')
        self.q('#wx-apply').click()
        self.assertEqual(self.actions(),[])
        self.q('.wx-confirm [data-action=close-dialog]').click()
        self.assertEqual(self.actions(),[])
        for i,k in enumerate(['tornado','fire_rain','lightning']):
            self.press('special',k)
            if k=='tornado':
                self.press('tornadoMode','time')
                self.q('#wx-tornadoCount').fill('3')
            elif k=='lightning':self.press('flashMode','time')
            self.q('#wx-apply').click()
            self.assertEqual(len(self.actions()),i)
            expect(self.q('#wx-confirm')).to_be_visible()
            self.q('#wx-confirm').evaluate('b=>{b.click();b.click()}')
            expect(self.q('#wx-stop')).to_be_visible()
            self.assertEqual(len(self.actions()),i+1)
            op=self.actions()[-1]
            self.assertTrue(op['confirmed']);self.assertEqual(op['plan']['kind'],k)
            if k!='lightning':self.assertEqual((op['plan']['col'],op['plan']['row']),(18,4))
            else:self.assertNotIn('col',op['plan'])
            self.stop()
        self.assertFalse(self.page.evaluate("__calls.some(c=>c.startsWith('modify_item'))"))

    def test_fire_rain_uses_actual_fall_column_and_height(self):
        self.tab('special');self.press('special','fire_rain')
        expect(self.q('#wx-fireCount')).to_have_value('1')
        self.q('#wx-col').fill('25');self.q('#wx-row').fill('0')
        expect(self.q('#wx-apply')).to_be_disabled()
        self.q('#wx-row').fill('11')
        expect(self.q('#wx-rule')).to_contain_text('从第 3 行降至第 11 行')
        self.q('#wx-apply').click()
        expect(self.q('.wx-confirm-coords')).to_contain_text('第 25 列 · 从第 3 行落到第 11 行 · 1 处落点')
        self.q('#wx-lead').select_option('0')
        self.q('#wx-confirm').click()
        expect(self.q('#wx-stop')).to_be_visible()
        request=self.actions()[0]
        self.assertEqual(request['lead_seconds'],0)
        self.assertEqual((request['plan']['row'],request['plan']['col'],request['plan']['count']),(11,25,1))
        self.stop()

    def test_map_mismatch_disables_positioned_effects(self):
        self.page.evaluate("__F.map_scan.world_session='e'.repeat(64)")
        self.q('#wx-refresh').click()
        expect(self.q('#wx-empty')).to_contain_text('不在同一局')
        self.tab('band')
        expect(self.q('#wx-apply')).to_be_disabled()
        self.tab('sky')
        expect(self.q('#wx-apply')).to_be_enabled()

    def test_stale_confirmation_dismissed_when_world_changes(self):
        self.tab('special');self.q('#wx-apply').click()
        expect(self.q('#wx-confirm')).to_be_visible()
        self.page.evaluate("__F.connection_status.world_session=__F.read_weather_control.world_session=__F.map_scan.world_session='d'.repeat(64)")
        self.refresh()
        expect(self.q('#wx-confirm')).to_have_count(0)
        self.assertFalse(self.actions())

    def test_read_only_and_disconnected_do_not_submit(self):
        self.page.evaluate("Object.assign(__F.connection_status,{build:123,writable:false,read_only_build:123})")
        self.refresh()
        expect(self.q('#wx-apply')).to_be_disabled()
        expect(self.q('#wx-message')).to_contain_text('27594712')
        self.page.evaluate("Object.assign(__F.connection_status,{connected:false,reason:'游戏已关闭'})")
        self.refresh()
        expect(self.q('#wx-message')).to_contain_text('游戏已关闭')
        self.assertFalse(self.actions())

    def test_failed_request_never_auto_retries(self):
        self.page.evaluate("window.replyError='当前天气已变化'")
        self.q('#wx-apply').click()
        expect(self.q('#wx-message')).to_contain_text('已变化')
        self.refresh()
        self.assertEqual(len(self.actions()),1)
        expect(self.q('#wx-apply')).to_be_enabled()
