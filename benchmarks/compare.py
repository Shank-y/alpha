"""Fixed local baseline task. No AI calls; subprocess launch is included in
Python/JS wall time and excluded from Alpha in-VM time, so these metrics are
reported separately, not as a speedup ratio."""
import hashlib,json,pathlib,statistics,subprocess,sys,time
root=pathlib.Path(__file__).resolve().parent
binary=pathlib.Path(sys.argv[1]).resolve()
alpha=json.loads(subprocess.check_output([str(binary),"benchmark",str(root/"tasks.json")]))
result={"alpha":alpha,"baselines":[]}
for name,command,file in [("Python",["python3"],root/"fibonacci.py"),("JavaScript",["node"],root/"fibonacci.js")]:
    timings=[]
    for _ in range(5):
        start=time.perf_counter_ns()
        output=subprocess.check_output(command+[str(file)])
        timings.append(time.perf_counter_ns()-start)
        assert output==b"610\n"
    result["baselines"].append({"language":name,"correct":True,"source_bytes":file.stat().st_size,"median_process_wall_ns":statistics.median(timings),"output_sha256":hashlib.sha256(output).hexdigest(),"ai_usage":None})
print(json.dumps(result))
