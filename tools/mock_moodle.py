import json, time, datetime
from http.server import BaseHTTPRequestHandler, HTTPServer
now=int(time.time())
courses=[dict(id=100+i, fullname=n, shortname=f"EF43{i:02d}", coursecategory="Semester Gasal 2026/2027", viewurl=f"http://127.0.0.1:8765/course/view.php?id={100+i}", progress=p, isfavourite=(i==1), hidden=False, startdate=now-90*86400, enddate=now+30*86400) for i,(n,p) in enumerate([("Matematika Diskrit (D)",40),("Pemrograman Berorientasi Objek (A)",75),("Struktur Data (A)",100),("Sistem Operasi (B)",10),("Teori Graf (A)",0)])]
def ev(i,name,mod,t,et="close",dur=0): return dict(id=i,name=name,modulename=mod,timestart=t,timesort=t,timeduration=dur,url=f"http://127.0.0.1:8765/mod/{mod}/view.php?id={i}",eventtype=et,normalisedeventtypetext="Course event",overdue=t<now,description="<p>Kerjakan sebelum deadline</p>",course=dict(id=101,fullname="Pemrograman Berorientasi Objek (A)"))
events=[ev(1,"[Mock Exam] Composition closes","quiz",now+3600*20),ev(2,"Tugas 3 is due","assign",now+86400*3,"due"),ev(3,"Zoom","zoom",now-86400,"zoom",10800),ev(4,"Kuis 2 opens","quiz",now+86400*6,"open")]
def month():
    d=datetime.date.today().replace(day=1); first=d.weekday()
    import calendar; n=calendar.monthrange(d.year,d.month)[1]
    weeks=[];w={"prepadding":[0]*first,"days":[]}
    for day in range(1,n+1):
        ts=int(datetime.datetime(d.year,d.month,day).timestamp())
        evs=[e for e in events if ts<=e["timestart"]<ts+86400]
        w["days"].append(dict(mday=day,timestamp=ts,istoday=(day==datetime.date.today().day),isweekend=datetime.date(d.year,d.month,day).weekday()>=5,events=evs))
        if len(w["prepadding"])+len(w["days"])==7: weeks.append(w); w={"prepadding":[],"days":[]}
    if w["days"]: weeks.append(w)
    return dict(periodname=d.strftime("%B %Y"),daynames=[{"shortname":x} for x in ["Mon","Tue","Wed","Thu","Fri","Sat","Sun"]],weeks=weeks)
state=dict(section=[dict(id=1,number=0,title="Introduction",cmlist=["11","12"]),dict(id=2,number=1,title="[W01] Introduction to Web Programming",cmlist=["15","13","14"]),dict(id=3,number=2,title="[W02] Styling and Page Layout",cmlist=["18","19","16","17"],current=True,hassummary=True)]+[dict(id=10+i,number=2+i,title=t,cmlist=[]) for i,t in enumerate(["[W03] Javascript Fundamentals","[W04] Service Worker, Accessibility, and Media","[W05] Quiz 1","[W06] Hypertext Preprocessor","[W07] Front-End Framework","[W08] Midterm Exam","[W09] Progressive Web Apps"],1)],cm=[dict(id="19",name="materi",module="folder",url=""),dict(id="18",name="materials",module="label",url=""),dict(id="11",name="Announcements",module="forum",url="http://127.0.0.1:8765/mod/forum/view.php?id=11"),dict(id="12",name="RPS",module="resource",url="http://127.0.0.1:8765/mod/resource/view.php?id=12"),dict(id="15",name="[Mock Exam] Composition",module="quiz",url="http://127.0.0.1:8765/mod/quiz/view.php?id=5"),dict(id="16",name="[W02] Zoom Meeting",module="zoom",url="http://127.0.0.1:8765/mod/zoom/view.php?id=16"),dict(id="17",name="[M02] Materials",module="resource",url="http://127.0.0.1:8765/mod/resource/view.php?id=17",completionstate=0),dict(id="13",name="Tugas 1",module="assign",url="http://127.0.0.1:8765/mod/assign/view.php?id=13",completionstate=0),dict(id="14",name="Materi",module="page",url="http://127.0.0.1:8765/mod/page/view.php?id=14",completionstate=1)])
ANS={}
class H(BaseHTTPRequestHandler):
    def log_message(self,*a): pass
    def send(self,body,ct="text/html"):
        b=body.encode() if isinstance(body,str) else body
        self.send_response(200); self.send_header("Content-Type",ct); self.send_header("Content-Length",str(len(b))); self.end_headers(); self.wfile.write(b)
    def do_GET(self):
        if "Cookie" not in self.headers or "MoodleSession=good" not in self.headers["Cookie"]:
            self.send_response(303); self.send_header("Location","/login/index.php"); self.end_headers(); return
        if self.path.startswith("/my/"): return self.send('<html><script>M.cfg={"sesskey":"abc123"}</script><div data-userid="7"></div><div class="userbutton"><span class="usertext">IM</span></div></html>')
        if self.path.startswith("/course/view.php"): return self.send('<html><ul class="topics"><li class="section" id="section-1"><h3 class="sectionname">[W01]</h3><ul><li class="activity folder modtype_folder hasinfo" id="module-19" data-for="cmitem" data-id="19"><div class="activity-altcontent text-break"><div class="flex-fill description-inner"><form method="get" action="/mod/folder/download_folder.php"><input type="hidden" name="id" value="19"><button type="submit">Download folder</button></form><div class="foldertree"><div class="fp-filename-icon"><span class="fp-icon"><img alt="Materi"></span><span class="fp-filename">Materi</span></div><div class="fp-filename-icon"><span class="fp-filename"><a href="http://127.0.0.1:8765/pluginfile.php/581770/mod_folder/content/0/1.%20Pengantar%20Kecerdasan%20Artifisial.pdf?forcedownload=1">1. Pengantar Kecerdasan Artifisial.pdf</a></span></div><div class="fp-filename-icon"><span class="fp-filename"><a href="http://127.0.0.1:8765/pluginfile.php/581770/mod_folder/content/0/2.%20Uninformed%20Search.pptx?forcedownload=1">2. Uninformed Search.pptx</a></span></div><div class="fp-filename-icon"><span class="fp-filename"><a href="http://127.0.0.1:8765/pluginfile.php/581770/mod_folder/content/0/bfs.py?forcedownload=1">bfs.py</a></span></div></div></div></div></li><li class="activity d-flex label modtype_label" id="module-18"><div class="generalsecactivitiescontent"><div class="activityinstance"><div class="title-activity-container"><div class="contentwithoutlink "><div class="no-overflow"><div class="no-overflow"><p><a href="https://docs.google.com/presentation/d/x/edit" target="_blank">Ketentuan</a><br><br><a href="http://svr.example/JARKOM26/A/">Rekap Pengumpulan Catatan</a></p><p>Computer Networks and The Internet</p><ul><li>[<a href="https://docs.google.com/presentation/d/a">SLIDE</a>] [<a href="https://drive.google.com/file/d/b/view">Book Chapter</a>]</li><li>[<a href="https://sharepoint.example/v1">Video</a>][<a href="https://sharepoint.example/s1">Sup 1</a>] Bagaimana Internet Bekerja</li></ul><p></p><p>The <a class="autolink" href="http://127.0.0.1:8765/mod/resource/view.php?id=17">Network Layer</a></p><ul><li>[<a href="https://docs.google.com/presentation/d/c">SLIDE</a>] [<a href="https://drive.google.com/file/d/d/view">Book Chapter</a>]&nbsp;<br><br><br></li></ul></div></div></div></div></div></div></li></ul></li><li class="section" id="section-2"><div class="content card-block" aria-labelledby="section-2 .sectionname a"><div class="summary card-text"><div class="no-overflow"><p>EAS hari Senin, 14 Desember 2026 jam 15.30 WIB di IF108.</p><p><a class="autolink" title="materi">Materi</a>:&nbsp;</p><p>1. Adversarial Search</p><p>2. CSP</p><p>Ketentuan EAS:&nbsp;</p><p>1. Boleh Membawa Kalkulator</p><p></p></div></div></div></li></ul></html>')
        if self.path.startswith("/user/profile"): return self.send('<div class="page-header-headings"><h1>Test Student</h1></div>')
        if "grade/report" in self.path: return self.send('<h1>Test Student</h1><div id="region-main"><div role="main"><h2>Courses I am taking</h2><table><tr><th>Course name</th><th>Grade</th></tr><tr><td>Struktur Data (A)</td><td>100.00</td></tr><tr><td>Teori Graf</td><td>-</td></tr></table></div></div>')
        if "quiz/attempt.php" in self.path:
            import re; pg=int((re.search(r"page=(\d+)",self.path) or [0,0])[1])
            qs=[("Apa output program berikut?","<pre><code>class P {\n    static void Main() {\n        Console.Write(1+2);\n    }\n}</code></pre>",["0","Error","3","12"]),("Manakah yang termasuk prinsip OOP?","",["Encapsulation","Compilation","Linking","Paging"])]
            t,code,opts=qs[pg]; slot=pg+1; nm=f"q9:{slot}_answer"; sel=ANS.get(nm)
            radios="".join(f'<div class="r0"><input type="radio" name="{nm}" value="{i}" id="{nm}{i}" {"checked" if sel==str(i) else ""}><div id="{nm}{i}_label"><span class="answernumber">{"abcd"[i]}. </span><div>{o}</div></div></div>' for i,o in enumerate(opts))
            nav="".join(f'<a class="qnbutton {"answersaved" if ANS.get(f"q9:{k+1}_answer") else "notyetanswered"} btn {"thispage" if k==pg else ""}" data-quiz-page="{k}" href="#">{k+1}</a>' for k in range(2))
            nxt='<input type="submit" name="next" value="Next page">'
            return self.send(f'<title>Quiz: [Mock Exam] Composition</title><form id="responseform" method="post" action="/mod/quiz/processattempt.php?cmid=5"><div class="que multichoice notyetanswered"><div class="info"><span class="qno">{slot}</span><div class="state">Not yet answered</div><div class="grade">Marked out of 5.00</div></div><div class="formulation"><input type="hidden" name="q9:{slot}_:sequencecheck" value="1"><div class="qtext"><p>{t}</p>{code}</div><div class="answer">{radios}</div></div></div>{nxt}<input type="hidden" name="attempt" value="1"><input type="hidden" name="thispage" value="{pg}"><input type="hidden" name="nextpage" value="{pg+1}"><input type="hidden" name="sesskey" value="abc123"><input type="hidden" name="slots" value="{slot}"></form><div class="qn_buttons">{nav}</div><script>M.mod_quiz.timer.init(Y, 1800, false);</script>')
        if "quiz/summary.php" in self.path:
            return self.send('<h1>[Mock Exam] Composition</h1><div id="region-main"><div role="main"><h2>Summary of attempt</h2><table><tr><th>Question</th><th>Status</th></tr>'+"".join(f"<tr><td>{k+1}</td><td>{'Answer saved' if ANS.get(f'q9:{k+1}_answer') else 'Not yet answered'}</td></tr>" for k in range(2))+'</table><form method="post" action="/mod/quiz/attempt.php"><input type="hidden" name="attempt" value="1"><button type="submit">Return to attempt</button></form><form method="post" action="/mod/quiz/processattempt.php"><input type="hidden" name="attempt" value="1"><input type="hidden" name="finishattempt" value="1"><input type="hidden" name="sesskey" value="abc123"><button type="submit">Submit all and finish</button></form></div></div>')
        if "quiz/review.php" in self.path and "attempt=77" in self.path:
            def que(n,cls,state,text,code,opts,chosen,fb):
                rows="".join(f'<div class="{"r0" if i%2==0 else "r1"}{(" "+cls) if i==chosen and cls in ("correct","incorrect") else ""}"><input type="radio" disabled id="q{n}a{i}" {"checked" if i==chosen else ""}><div id="q{n}a{i}_label" data-region="answer-label"><span class="answernumber">{"abcde"[i]}. </span><div class="flex-fill ms-1">{o}</div></div></div>' for i,o in enumerate(opts))
                pre=f"<pre><code>{code}</code></pre>" if code else ""
                return f'<div class="que multichoice deferredfeedback {cls}"><div class="info"><h3 class="no">Question <span class="qno">{n}</span></h3><div class="state">{state}</div><div class="grade">Mark {"5.00" if cls=="correct" else "0.00"} out of 5.00</div></div><div class="content"><div class="formulation clearfix"><h4 class="accesshide">Question text</h4><div class="qtext"><p>{text}</p>{pre}</div><fieldset class="ablock"><legend class="prompt sr-only">Select one:</legend><div class="answer">{rows}</div></fieldset></div><div class="outcome clearfix"><h4 class="accesshide">Feedback</h4><div class="feedback"><div class="specificfeedback"></div><div class="generalfeedback">{fb}</div></div></div></div></div>'
            CODE='using System;\n\nclass Counter\n{\n    public int value;\n\n    public void Increment()\n    {\n        value++;\n    }\n}\n\nclass Program\n{\n    static void Main()\n    {\n        Counter c1 = new Counter();\n        Counter c2 = new Counter();\n        c1.Increment();\n        c1.Increment();\n        c2.Increment();\n        Console.WriteLine(c1.value + " " + c2.value);\n    }\n}'
            body=que(1,"correct","Correct","Apa output program berikut?",CODE.replace("<","&lt;"),["2 1","1 1","2 2","3 3","1 2"],0,"c1 dan c2 adalah dua object berbeda, sehingga nilai value masing-masing disimpan terpisah. c1 di-increment dua kali (2) dan c2 sekali (1).")
            body+=que(2,"incorrect","Incorrect","Access modifier default untuk member class di C# adalah?","",["public","private","internal","protected"],0,"Member class tanpa modifier bersifat private.")
            summ='<table class="generaltable generalbox quizreviewsummary"><tr><th>Status</th><td>Finished</td></tr><tr><th>Started</th><td>Sunday, 18 October 2026, 4:14 PM</td></tr><tr><th>Duration</th><td>5 mins 35 secs</td></tr><tr><th>Grade</th><td><b>5.00</b> out of 10.00 (<b>50</b>%)</td></tr></table>'
            return self.send('<title>[Mock Exam] Class and Object: Attempt review | myITS Classroom</title><div id="page-header"><h1>Pemrograman Berorientasi Objek (A)</h1></div><div id="region-main"><div role="main">'+summ+body+'</div></div>')
        if "quiz/review.php" in self.path:
            return self.send('<h1>Review</h1><div id="region-main"><div role="main"><table><tr><th>Status</th><td>Finished</td></tr><tr><th>Grade</th><td>'+str(5*sum(1 for k in ("q9:1_answer","q9:2_answer") if ANS.get(k)== {"q9:1_answer":"2","q9:2_answer":"0"}[k]))+'.00 out of 10.00</td></tr></table></div></div>')
        if "quiz/view.php" in self.path:
            def card(n,status,rows,att):
                tr="".join(f'<tr><th class="cell">{k}</th><td class="cell">{v}</td></tr>' for k,v in rows)
                rev=f'<form method="post" action="/mod/quiz/review.php"><input type="hidden" name="attempt" value="{att}"><input type="hidden" name="cmid" value="5"><input type="hidden" name="sesskey" value="abc123"><button type="submit" class="btn btn-secondary">Review</button></form>' if status=="Finished" else ""
                return f'<li class="col"><div class="card h-100"><div class="card-body"><h4 class="card-title my-0">Attempt {n}</h4><table class="generaltable generalbox quizreviewsummary"><caption class="visually-hidden">Attempt {n} summary</caption><tbody><tr><th class="cell">Status</th><td class="cell">{status}</td></tr>{tr}</tbody></table>{rev}</div></div></li>'
            cards=card(3,"In progress",[("Started","Saturday, 12 December 2026, 10:01 AM")],0)+card(2,"Finished",[("Started","Sunday, 18 October 2026, 6:13 PM"),("Completed","Sunday, 18 October 2026, 6:36 PM"),("Duration","22 mins 56 secs"),("Grade","90.00 out of 100.00")],77)+card(1,"Finished",[("Started","Sunday, 18 October 2026, 4:51 PM"),("Completed","Sunday, 18 October 2026, 5:23 PM"),("Duration","32 mins 17 secs"),("Grade","50.00 out of 100.00")],77)
            return self.send('<title>8522_51100_EF4302_Pemrograman Berorientasi Objek (E): [Mock Exam] Polymorphism | myITS Classroom</title><div id="page-header"><h1 class="h2 header-heading">[Mock Exam] Polymorphism</h1></div><div data-region="activity-dates"><div><strong>Opened:</strong> Tuesday, 15 September 2026, 12:00 AM</div><div><strong>Closes:</strong> Friday, 18 December 2026, 11:59 PM</div></div><div id="region-main"><div role="main"><nav><a href="/course/view.php?id=101">Jaringan Komputer (A)</a></nav><div class="tertiary-navigation"><form method="post" action="/mod/quiz/startattempt.php"><input type="hidden" name="cmid" value="5"><input type="hidden" name="sesskey" value="abc123"><button type="submit" class="btn btn-primary">Continue your attempt</button></form></div><div class="box py-3 quizinfo"><p>Time limit: 30 mins</p><p>Grading method: Highest grade</p></div><h3>Highest grade: 90.00 / 100.00.</h3><h3>Your attempts</h3><ul class="list-unstyled row row-cols-1">'+cards+'</ul><div class="box py-3 quizattempt"></div></div></div>')
        if "resource" in self.path: 
            self.send_response(200); self.send_header("Content-Type","application/pdf"); self.send_header("Content-Disposition",'attachment; filename="RPS Matdis.pdf"'); self.end_headers(); self.wfile.write(b"%PDF-1.4 test"); return
        return self.send('<h1>Tugas 1</h1><div id="region-main"><div role="main"><div class="activity-description"><div class="no-overflow"><p>Buat program linked list.</p></div></div><h3>Submission status</h3><table class="generaltable"><tr><th>Submission status</th><td>No attempt</td></tr><tr><th>Due date</th><td>Friday, 18 December 2026</td></tr></table><a href="http://127.0.0.1:8765/pluginfile.php/1/mod_assign/intro/soal.pdf">soal.pdf</a></div></div>')
    def do_POST(self):
        if "quiz/" in self.path:
            from urllib.parse import parse_qsl
            n=int(self.headers.get("Content-Length",0)); f=dict(parse_qsl(self.rfile.read(n).decode()))
            print("POST",self.path,{k:v for k,v in f.items() if k!="sesskey"},flush=True)
            if "startattempt" in self.path or self.path.endswith("/quiz/attempt.php"): loc="/mod/quiz/attempt.php?attempt=1&cmid=5"
            elif f.get("finishattempt")=="1": loc="/mod/quiz/review.php?attempt=1"
            else:
                for k,v in f.items():
                    if k.endswith("_answer"): ANS[k]=v
                np=int(f.get("nextpage","0")); loc="/mod/quiz/summary.php?attempt=1" if np==-1 else f"/mod/quiz/attempt.php?attempt=1&cmid=5&page={np}"
            self.send_response(303); self.send_header("Location",loc); self.end_headers(); return
        n=int(self.headers.get("Content-Length",0)); req=json.loads(self.rfile.read(n))[0]; m=req["methodname"]; a=req["args"]
        if m=="core_course_get_enrolled_courses_by_timeline_classification":
            c=a["classification"]; lst=[x for x in courses if c in("all","inprogress") or (c=="favourites" and x["isfavourite"])]
            data={"courses":lst}
        elif m=="core_calendar_get_action_events_by_timesort": data={"events":[]}
        elif m=="core_calendar_get_calendar_upcoming_view": data={"events":[e for e in events if e["timestart"]>now]}
        elif m=="core_calendar_get_calendar_monthly_view": data=month()
        elif m=="core_courseformat_get_state": data=json.dumps(state)
        elif m=="message_popup_get_popup_notifications": data={"notifications":[dict(subject="Tugas 3 dinilai",smallmessage="Nilai kamu 90",timecreated=now-3600,contexturl="",read=False)]}
        elif m=="core_completion_update_activity_completion_status_manually":
            print("COMPLETION",a,flush=True)
            ok=False
            for c in state["cm"]:
                if c["id"]==str(a["cmid"]) and "completionstate" in c:
                    c["completionstate"]=1 if a["completed"] else 0; ok=True
            if not ok:
                return self.send(json.dumps([{"error":True,"exception":{"message":"Invalid course module ID","errorcode":"invalidcoursemodule"}}]),"application/json")
            data={"status":True,"warnings":[]}
        elif m=="core_course_set_favourite_courses":
            for x in courses:
                if x["id"]==a["courses"][0]["id"]: x["isfavourite"]=a["courses"][0]["favourite"]
            data={"warnings":[]}
        else: data=None
        self.send(json.dumps([{"error":False,"data":data}]),"application/json")
HTTPServer(("127.0.0.1",8765),H).serve_forever()
