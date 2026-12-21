package org.neuzot.dial;

import android.app.*;
import android.content.*;
import android.hardware.input.InputManager;
import android.os.Bundle;
import android.os.PowerManager;
import android.provider.Settings;
import android.text.InputType;
import android.view.*;
import android.widget.*;
import java.util.*;
import java.util.concurrent.*;

public class Main extends Activity implements InputManager.InputDeviceListener {
    private static final String[] SLOTS = {"시계 방향","반시계 방향","다이얼 누름",
        "버튼 1","버튼 2","버튼 3","버튼 4","버튼 5","버튼 6","버튼 7"};
    private static final String[] ACTIONS = {"전송 안 함","음량 +","음량 −","음소거 전환","이전 곡","재생 / 일시정지","다음 곡"};
    private final ThreadPoolExecutor worker = new ThreadPoolExecutor(1,1,0,TimeUnit.SECONDS,
        new ArrayBlockingQueue<Runnable>(12));
    private final Button[] slots = new Button[10], choices = new Button[10];
    private InputManager manager;
    private LinearLayout page;
    private Button device, toggle;
    private TextView last, network;
    private Button rotation, moveMute, operation, control, notifications, battery;
    private SharedPreferences settings;
    private boolean resumed;
    private TextView lockedCounts;
    private EditText host;
    private Button pc, policy, remove, updateHost;
    private ProfileStore profiles;
    private Wire checking;
    private AlertDialog consent;
    private static final String[] POLICIES={"자동 연결","요청 시 연결","거부"};
    private InputDevice selected;
    private Mapping map;
    private SharedPreferences prefs;
    private int learning = -1, count;
    private Button retry,allow,reject;
    private Scanner scanner;
    private boolean pendingScan;

    private TextView label(String text, int size) {
        TextView v = new TextView(this);
        v.setText(text);
        v.setTextSize(size);
        v.setPadding(0,16,0,12);
        page.addView(v);
        return v;
    }

    private Button button(LinearLayout parent, String title, View.OnClickListener listener) {
        Button b = new Button(this);
        b.setText(title);
        b.setAllCaps(false);
        b.setOnClickListener(listener);
        if (parent == page) parent.addView(b, -1, -2);
        else parent.addView(b,new LinearLayout.LayoutParams(0,-2,1));
        return b;
    }

    private EditText field(String hint, int type) {
        EditText v = new EditText(this);
        v.setHint(hint);
        v.setSingleLine();
        v.setInputType(type);
        v.setSaveEnabled(false);
        page.addView(v);
        return v;
    }

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        manager = getSystemService(InputManager.class);
        ScrollView scroll = new ScrollView(this);
        page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        int pad = (int)(16*getResources().getDisplayMetrics().density);
        page.setPadding(pad,pad,pad,pad);
        scroll.setOnApplyWindowInsetsListener((v,i)->{
            v.setPadding(i.getSystemWindowInsetLeft(),i.getSystemWindowInsetTop(),
                i.getSystemWindowInsetRight(),i.getSystemWindowInsetBottom());
            return i;
        });
        scroll.addView(page);
        setContentView(scroll);
        label("Neuzot Dial",26);
        settings=RotationService.settings(this);
        toggle=button(page,"PC 전송 시작",v->{
            if (canStop()) {stopSending(); refresh();}
            else {
                learning=-1;
                refresh();
                if (!RotationService.start()) network.setText("접근성 서비스를 켜고 다이얼과 PC를 등록하세요.");
            }
        });
        retry=button(page,"PC 다시 탐색",v->RotationService.retry(null));
        allow=button(page,"이번 네트워크에서 허용",null);
        reject=button(page,"거절",null);
        network=label("",15);
        network.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        lockedCounts=label("",15);
        lockedCounts.setVisibility(View.GONE);
        label("제어 중에는 다른 앱과 잠금 화면에서도 등록한 키가 동작합니다. 모드 변경은 제어를 중지한 뒤 가능합니다.",14);
        operation=button(page,"",v->chooseMode("dedicated","운용 모드","일반 · 직접 시작","전용 중계기 · 재부팅 후 첫 잠금 해제 시 재개"));
        control=button(page,"",v->chooseMode("switch","제어 모드","PC 전용 · PC 사용 불가 시 입력 무시","자동 전환 · PC 사용 불가 시 원래 키를 폰에 전달"));
        label("01   권한과 절전",19);
        rotation=button(page,"",v->new AlertDialog.Builder(this)
            .setTitle("접근성 · Neuzot Dial 다이얼 제어")
            .setMessage("설치된 앱에서 다이얼 제어를 켜세요. Android가 다른 키도 전달할 수 있습니다. 선택한 장치의 등록된 키만 제어에 사용합니다.")
            .setPositiveButton("설정 열기",(dialog,id)->openSettings(new Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)))
            .setNegativeButton("취소",null).show());
        notifications=button(page,"",v->openSettings(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
            .putExtra(Settings.EXTRA_APP_PACKAGE,getPackageName())));
        battery=button(page,"",v->openSettings(new Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)));
        label("요청 시 연결은 앱에서도 승인할 수 있습니다. 절전 중 연결이 자주 끊기면 배터리 최적화 목록에서 Neuzot Dial을 제외하세요.",14);
        label("02   다이얼 선택과 입력 등록",19);
        device=button(page,"",v->pick());
        last=label("",15);
        last.setAccessibilityLiveRegion(View.ACCESSIBILITY_LIVE_REGION_POLITE);
        moveMute=button(page,"K164 음소거를 다이얼 누름으로 이동",v->{
            if (!map.misplacedMute()) return;
            stopSending();
            learning=-1;
            map.signals[2]=map.signals[0];
            map.signals[0]=null;
            prefs.edit().remove("s0").putString("s2",map.signals[2]).apply();
            refresh();
        });
        label("왼쪽을 누른 뒤 한 번 조작하세요. 다시 누르면 취소, 길게 누르면 삭제합니다. 오른쪽에서 동작을 고르세요.",14);
        for (int i=0;i<10;i++) {
            final int n=i;
            LinearLayout row = new LinearLayout(this);
            page.addView(row,-1,-2);
            slots[i]=button(row,"",v->{
                boolean cancel=learning==n;
                stopSending();
                learning=cancel ? -1 : n;
                refresh();
            });
            slots[i].setOnLongClickListener(v->{
                stopSending();
                learning=-1;
                map.signals[n]=null;
                prefs.edit().remove("s"+n).apply();
                refresh();
                return true;
            });
            choices[i]=button(row,"",v->{
                stopSending();
                learning=-1;
                refresh();
                SharedPreferences current=prefs;
                new AlertDialog.Builder(this).setTitle(SLOTS[n]).setItems(ACTIONS,(dialog,id)->{
                    if (selected==null || current!=prefs) return;
                    map.actions[n]=id;
                    prefs.edit().putInt("a"+n,id).apply();
                    refresh();
                }).show();
            });
        }
        label("03   PC 연결  ·  TCP 39170",19);
        profiles=profiles(this);
        pc=button(page,"",v->chooseProfile());
        policy=button(page,"",v->{
            ProfileStore.Profile p=profiles.selected();
            if (p==null) return;
            new AlertDialog.Builder(this).setTitle("연결 정책").setItems(POLICIES,(d,i)->
                changeProfile(()->profiles.save(p.id,p.name,p.host,ControlPolicy.Policy.values()[i]))).show();
        });
        remove=button(page,"선택한 PC 삭제",v->{
            ProfileStore.Profile p=profiles.selected();
            if (p==null) return;
            new AlertDialog.Builder(this).setTitle(p.name+" 삭제")
                .setMessage("제어를 중지하고 이 폰에서 연결 키를 삭제합니다.")
                .setPositiveButton("삭제",(d,i)->changeProfile(()->profiles.remove(p.id)))
                .setNegativeButton("취소",null).show();
        });
        button(page,"PC QR 코드 스캔",v->{
            stopSending();
            learning=-1;
            refresh();
            if (checkSelfPermission(android.Manifest.permission.CAMERA)==0) openScanner();
            else requestPermissions(new String[]{android.Manifest.permission.CAMERA},42);
        });
        host=field("PC의 내부 IPv4 주소",InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_URI);
        updateHost=button(page,"제어 중 · 기존 키로 주소 인증 후 변경",v->{
            try {RotationService.retry(Wire.address(host.getText().toString().trim()));}
            catch (Exception error) {network.setText("내부 IPv4 주소를 확인하세요.");}
        });
        button(page,"새 PC 키 직접 입력",v->{
            EditText secret=new EditText(this);
            secret.setInputType(InputType.TYPE_CLASS_TEXT|InputType.TYPE_TEXT_VARIATION_PASSWORD);
            secret.setSaveEnabled(false);
            secret.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
            new AlertDialog.Builder(this).setTitle("연결 키 64자리").setView(secret)
                .setPositiveButton("인증",(d,i)->{
                    try {
                        verifyPairing(new Pairing("neuzot-dial-v1:"+host.getText().toString().trim()+":"+secret.getText().toString().trim()));
                    } catch (Exception e) {network.setText("내부 IPv4 주소와 연결 키를 확인하세요.");}
                }).setOnDismissListener(d->secret.getText().clear()).setNegativeButton("취소",null).show();
        });
        resolveDial();
    }

    private boolean canStop() {
        return RotationService.current()!=null || checking!=null ||
            (settings.getBoolean("dedicated",false) && settings.getBoolean("enabled",false));
    }

    private void chooseMode(String key,String title,String normal,String alternate) {
        new AlertDialog.Builder(this).setTitle(title)
            .setSingleChoiceItems(new String[]{normal,alternate},settings.getBoolean(key,false)?1:0,(d,i)->{
                d.dismiss();
                if (canStop()) return;
                if (!settings.edit().putBoolean(key,i==1).putBoolean("enabled",false).commit())
                    Toast.makeText(this,"설정을 저장하지 못했습니다.",Toast.LENGTH_LONG).show();
                refresh();
            }).setNegativeButton("취소",null).show();
    }

    private void openSettings(Intent intent) {
        try {startActivity(intent);}
        catch (ActivityNotFoundException e) {startActivity(new Intent(Settings.ACTION_SETTINGS));}
    }

    private void openScanner() {
        pendingScan=false;
        scanner=new Scanner(this);
        scanner.show();
    }

    @Override public void onRequestPermissionsResult(int request,String[] permissions,int[] grants) {
        super.onRequestPermissionsResult(request,permissions,grants);
        if (request!=42) return;
        if (grants.length==0 || grants[0]!=0) {
            network.setText("카메라 권한이 필요합니다. 주소와 키를 직접 입력할 수도 있습니다.");
            return;
        }
        if (resumed) openScanner();
        else pendingScan=true;
    }

    static ProfileStore profiles(Context context) {
        SharedPreferences prefs=context.getSharedPreferences("pc-profiles",MODE_PRIVATE);
        return new ProfileStore(new ProfileStore.Storage() {
            public Map<String,String> read() {
                Map<String,String> data=new HashMap<>();
                for (String id:prefs.getAll().keySet()) data.put(id,prefs.getString(id,null));
                return data;
            }
            public void write(Map<String,String> data) {
                SharedPreferences.Editor editor=prefs.edit().clear();
                for (Map.Entry<String,String> e:data.entrySet()) editor.putString(e.getKey(),e.getValue());
                if (!editor.commit()) throw new IllegalStateException();
            }
        },new ProfileKeys());
    }

    void showProfile() {
        ProfileStore.Profile p=profiles.selected();
        pc.setText(p==null ? "등록 PC 선택" : p.name+" · "+p.host+" · 변경");
        policy.setText(p==null ? "연결 정책" : "연결 정책 · "+POLICIES[p.policy.ordinal()]);
        policy.setEnabled(p!=null);
        remove.setEnabled(p!=null);
        host.setText(p==null ? "" : p.host);
    }

    private void chooseProfile() {
        List<ProfileStore.Profile> list=profiles.all();
        String[] items=new String[list.size()];
        for (int i=0;i<items.length;i++) items[i]=list.get(i).name+" · "+list.get(i).host;
        AlertDialog.Builder dialog=new AlertDialog.Builder(this).setTitle("등록 PC 선택");
        if (list.isEmpty()) dialog.setMessage("QR을 스캔하거나 주소와 키를 입력하세요.");
        else dialog.setItems(items,(d,i)->changeProfile(()->profiles.select(list.get(i).id)));
        dialog.setNegativeButton("취소",null).show();
    }

    private void changeProfile(Runnable edit) {
        stopSending();
        try {edit.run();}
        catch (RuntimeException e) {network.setText("PC 설정을 변경하지 못했습니다. 저장소와 키 상태를 확인하세요.");}
        showProfile();
        refresh();
    }

    void verifyPairing(Pairing pairing) {
        stopSending();
        verify(pairing.client,()->{
            EditText name=new EditText(this);
            name.setSaveEnabled(false);
            name.setHint("PC 이름");
            name.setText(pairing.host);
            consent=new AlertDialog.Builder(this).setTitle("PC 인증 완료 · "+pairing.host)
                .setMessage("연결 키를 Android Keystore에 저장하고 이 PC를 선택할까요? 제어를 켜면 자동 연결됩니다.")
                .setView(name).setPositiveButton("저장",(d,i)->{
                    String title=name.getText().toString().trim();
                    changeProfile(()->profiles.register(title.isEmpty()?pairing.host:title,
                        pairing.host,ControlPolicy.Policy.AUTO,pairing.keyBytes()));
                }).setNegativeButton("취소",null).setOnDismissListener(d->consent=null).show();
        });
    }

    private void verify(Wire client,Runnable success) {
        learning=-1;
        checking=client;
        refresh();
        host.setEnabled(false);
        toggle.setText("인증 취소");
        network.setText("PC 인증 확인 중…");
        worker.execute(()->{
            try {
                client.send(0);
                runOnUiThread(()->{
                    if (checking!=client || !resumed) return;
                    checking=null;
                    stopSending();
                    success.run();
                });
            } catch (Exception failure) {
                runOnUiThread(()->{
                    if (checking!=client || !resumed) return;
                    stopSending();
                    network.setText(TransferStatus.error(failure));
                });
            }
        });
    }

    void addressSaveFailed() {
        Toast.makeText(this,"인증한 주소를 저장하지 못했습니다.",Toast.LENGTH_LONG).show();
    }

    void showControl(Controller.Snapshot state,boolean notifications) {
        boolean active=state!=null && state.enabled;
        boolean pending=active && state.token!=0;
        boolean stopping=canStop();
        operation.setEnabled(!stopping);
        control.setEnabled(!stopping);
        operation.setText(settings.getBoolean("dedicated",false) ? "운용 모드 · 전용 중계기" : "운용 모드 · 일반");
        control.setText(settings.getBoolean("switch",false) ? "제어 모드 · 자동 전환" : "제어 모드 · PC 전용");
        toggle.setEnabled(stopping || registration().contains("descriptor"));
        toggle.setText(checking!=null ? "인증 취소" : active ? "즉시 중지" : stopping ? "자동 재개 중지" : "PC 전송 시작");
        updateHost.setEnabled(active && state.canProbe);
        retry.setEnabled(active && state.canProbe);
        allow.setVisibility(pending ? View.VISIBLE : View.GONE);
        reject.setVisibility(pending ? View.VISIBLE : View.GONE);
        if (pending) {
            allow.setOnClickListener(v->RotationService.answer(state,true));
            reject.setOnClickListener(v->RotationService.answer(state,false));
        }
        if (!active) {
            if (checking==null && stopping) network.setText("제어 불가 · 자동 재개 대기 중");
            else if (lockedCounts.getVisibility()==View.VISIBLE) network.setText("제어 중지");
            lockedCounts.setVisibility(View.GONE);
            return;
        }
        learning=-1;
        network.setText(state.approval+" · "+state.discovery+
            (pending && !notifications ? "\n알림 꺼짐 · 여기에서 승인하세요." : ""));
        lockedCounts.setVisibility(View.VISIBLE);
        String auth=state.lastAuth<0 ? "인증 기록 없음" : "최근 인증 "+
            android.text.format.DateFormat.getTimeFormat(this).format(new Date(System.currentTimeMillis()
                -(android.os.SystemClock.elapsedRealtime()-state.lastAuth)));
        lockedCounts.setText(state.device+" · "+state.path+" · "+auth+"\n"+state.result);
    }

    private SharedPreferences registration() {
        return getSharedPreferences("registered-dial",MODE_PRIVATE);
    }

    static int resolveId(InputManager manager, String descriptor) {
        ArrayList<DialRegistry.Device> devices=new ArrayList<>();
        for (int id:manager.getInputDeviceIds()) {
            InputDevice d=manager.getInputDevice(id);
            if (d!=null) devices.add(new DialRegistry.Device(id,d.getDescriptor(),d.isExternal(),d.isVirtual()));
        }
        return DialRegistry.resolve(descriptor,devices.toArray(new DialRegistry.Device[0]));
    }

    private static boolean matches(InputDevice d, String descriptor) {
        return d!=null && DialRegistry.eligible(d.getId(),d.isExternal(),d.isVirtual())
            && descriptor!=null && descriptor.equals(d.getDescriptor());
    }

    private void resolveDial() {
        RotationService.resolveRegistration(manager,0);
        String descriptor=registration().getString("descriptor",null);
        int id=resolveId(manager,descriptor);
        InputDevice current=id>0 ? manager.getInputDevice(id) : null;
        if (!matches(current,descriptor)) current=null;
        if (current!=null && matches(selected,descriptor) && selected.getId()==id) {
            selected=current;
            device.setText(current.getName()+"  #"+id+" · 변경");
            return;
        }
        if (map==null || selected!=null || current!=null) select(current);
        if (current==null) last.setText(descriptor==null ? "D100H를 선택하세요."
            : id<0 ? "같은 장치가 여러 개입니다. 하나만 연결하고 다시 선택하세요." : "등록한 다이얼 연결 대기 중");
    }

    private void pick() {
        ArrayList<InputDevice> items = new ArrayList<>();
        ArrayList<String> names = new ArrayList<>();
        for (int id:manager.getInputDeviceIds()) {
            InputDevice d=manager.getInputDevice(id);
            if (d!=null && DialRegistry.eligible(id,d.isExternal(),d.isVirtual()) && d.getDescriptor()!=null && !d.getDescriptor().trim().isEmpty()) {
                items.add(d);
                names.add(d.getName()+"  #"+id);
            }
        }
        AlertDialog.Builder picker=new AlertDialog.Builder(this).setTitle("진단할 장치 선택");
        if (items.isEmpty()) picker.setMessage("외부 장치가 없습니다. Bluetooth 연결 후 다시 누르세요.");
        else picker.setItems(names.toArray(new String[0]),(dialog,i)->{
            InputDevice choice=items.get(i);
            String descriptor=choice.getDescriptor();
            int id=resolveId(manager,descriptor);
            if (id!=choice.getId()) {
                last.setText(id<0 ? "같은 장치가 여러 개입니다. 하나만 연결하고 다시 선택하세요."
                    : "장치가 변경되었습니다. 다시 선택하세요.");
                return;
            }
            stopSending();
            registration().edit().putString("descriptor",descriptor).apply();
            resolveDial();
        });
        if (registration().contains("descriptor")) picker.setNeutralButton("등록 해제",(dialog,i)->{
            stopSending();
            registration().edit().remove("descriptor").apply();
            resolveDial();
        });
        picker.setNegativeButton("취소",null).show();
    }

    static SharedPreferences mappingPrefs(Context context,String descriptor) {
        return context.getSharedPreferences("dial-"+UUID.nameUUIDFromBytes(
            descriptor.getBytes(java.nio.charset.StandardCharsets.UTF_8)),MODE_PRIVATE);
    }

    static Mapping mapping(SharedPreferences prefs) {
        Mapping map=new Mapping();
        if (prefs!=null) for (int i=0;i<10;i++) {
            map.signals[i]=prefs.getString("s"+i,null);
            map.actions[i]=prefs.getInt("a"+i,map.actions[i]);
        }
        return map;
    }

    private void select(InputDevice d) {
        selected=d;
        count=0;
        learning=-1;
        prefs=d==null ? null : mappingPrefs(this,d.getDescriptor());
        map=mapping(prefs);
        device.setText(d==null?"외부 장치 선택":d.getName()+"  #"+d.getId()+" · 변경");
        last.setText(d==null?"D100H를 선택하세요.":"선택한 장치에서 입력을 기다리는 중");
        refresh();
    }

    private void refresh() {
        if (resumed) RotationService.attach(this);
        moveMute.setVisibility(map.misplacedMute()?View.VISIBLE:View.GONE);
        for (int i=0;i<10;i++) {
            slots[i].setEnabled(selected!=null);
            choices[i].setEnabled(selected!=null);
            slots[i].setText(SLOTS[i]+"\n"+(learning==i?"입력 대기…":map.signals[i]==null?"등록":map.signals[i]));
            choices[i].setText(ACTIONS[map.actions[i]]);
        }
    }

    private void stopSending() {
        if (checking!=null) checking.cancel();
        checking=null;
        learning=-1;
        if (!RotationService.stop(this))
            Toast.makeText(this,"중지 상태 저장 실패 · 접근성 설정에서 다이얼 제어를 꺼 주세요.",Toast.LENGTH_LONG).show();
        lockedCounts.setVisibility(View.GONE);
        worker.getQueue().clear();
        host.setEnabled(true);
        toggle.setText("PC 전송 시작");
        network.setText("제어 중지");
    }

    private boolean accepts(InputEvent e) {
        if (selected==null || selected.getId()!=e.getDeviceId()) return false;
        InputDevice d=e.getDevice();
        return d!=null && Mapping.accepts(selected.getId(),d.getId(),d.isExternal(),d.isVirtual(),
            selected.getDescriptor().equals(d.getDescriptor()))
            && resolveId(manager,selected.getDescriptor())==selected.getId();
    }

    boolean rotationReady() {
        return resumed && hasWindowFocus() && selected!=null && learning>=0 && RotationService.current()==null;
    }

    void rotationStatus(boolean connected, boolean active) {
        rotation.setText(!connected ? "접근성 미연결 · 다이얼 제어 켜기" :
            active ? "접근성 연결됨 · 필터 요청 중" : "접근성 연결됨 · 필터 꺼짐");
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (resumed) RotationService.attach(this);
    }

    boolean receiveRotation(KeyEvent e) {
        return Mapping.volumeKey(e.getKeyCode()) && registerKey(e,"회전 진단 · ");
    }

    private boolean registerKey(KeyEvent e,String source) {
        boolean learningKey=rotationReady() && accepts(e) && !KeyEvent.isModifierKey(e.getKeyCode());
        int result=RotationService.registrationKey(e,learningKey);
        if (result==1) handleKey(e,source);
        return result!=0;
    }

    @Override public boolean dispatchKeyEvent(KeyEvent e) {
        return registerKey(e,"") || super.dispatchKeyEvent(e);
    }

    static int modifiers(KeyEvent e) {
        return e.getMetaState() & (KeyEvent.META_CTRL_ON|KeyEvent.META_SHIFT_ON|KeyEvent.META_ALT_ON|KeyEvent.META_META_ON);
    }

    private void handleKey(KeyEvent e, String source) {
        if (e.getAction()==KeyEvent.ACTION_DOWN && !KeyEvent.isModifierKey(e.getKeyCode())) {
            if (e.getKeyCode()==0 && e.getScanCode()==0) last.setText("식별할 수 없는 키");
            else input(LockedKeys.signal(e.getKeyCode(),e.getScanCode(),modifiers(e)),source+KeyEvent.keyCodeToString(e.getKeyCode()),e.getRepeatCount()>0);
        }
    }

    @Override public boolean dispatchGenericMotionEvent(MotionEvent e) {
        if (accepts(e) && e.getActionMasked()==MotionEvent.ACTION_SCROLL) {
            for (int axis:new int[]{MotionEvent.AXIS_SCROLL,MotionEvent.AXIS_VSCROLL,MotionEvent.AXIS_HSCROLL}) {
                float value=e.getAxisValue(axis);
                if (value!=0) {
                    String signal="A"+axis+(value>0?"+":"−");
                    if (rotationReady()) {
                        input(signal,MotionEvent.axisToString(axis),false);
                        return true;
                    }
                    if (resumed && hasWindowFocus() &&
                        RotationService.axis(selected.getDescriptor(),signal)) return true;
                    break;
                }
            }
        }
        return super.dispatchGenericMotionEvent(e);
    }

    private void input(String signal,String name,boolean repeat) {
        int index=map.slot(signal);
        String info=(++count)+" · "+name+" · "+signal;
        if (learning>=0 && !repeat) {
            int n=learning;
            learning=-1;
            int old=map.learn(n,signal);
            if (old>=0 && old!=n) info+=" · 중복 신호 ("+SLOTS[old]+")";
            else {
                prefs.edit().putString("s"+n,signal).apply();
                info+=" · "+SLOTS[n]+" 등록됨";
            }
            refresh();
            Toast.makeText(this,info,Toast.LENGTH_SHORT).show();
            last.setText(info);
            return;
        }
        last.setText(info+(index<0?" · 미등록":" · "+SLOTS[index])+(repeat?" · 반복":""));
    }

    @Override protected void onResume() {
        super.onResume();
        resumed=true;
        notifications.setText("승인 알림 설정 · "+(RotationService.notifications(this)?"켜짐":"꺼짐"));
        battery.setText("배터리 최적화 설정 · "+(getSystemService(PowerManager.class)
            .isIgnoringBatteryOptimizations(getPackageName())?"제외됨":"적용 중"));
        showProfile();
        manager.registerInputDeviceListener(this,null);
        resolveDial();
        RotationService.attach(this);
        if (pendingScan) openScanner();
    }

    @Override protected void onPause() {
        resumed=false;
        if (consent!=null) consent.dismiss();
        if (checking!=null) stopSending();
        if (scanner!=null) {scanner.dismiss();scanner=null;}
        RotationService.detach(this);
        manager.unregisterInputDeviceListener(this);
        learning=-1;
        super.onPause();
    }

    @Override protected void onDestroy() {
        worker.shutdownNow();
        super.onDestroy();
    }
    public void onInputDeviceRemoved(int id) {
        RotationService.resolveRegistration(manager,id);
        resolveDial();
    }
    public void onInputDeviceChanged(int id) {resolveDial();}
    public void onInputDeviceAdded(int id) {resolveDial();}
}
