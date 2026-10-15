import sys,importlib
sys.path.insert(0,"/workspace/veridian-os/tools")
u58=importlib.import_module("run-u58-tcg")
u58.base.diagnose=u58.u55.u54.u53.u50.diagnose
u58.base.main(build_image=u58.build,drive=u58.exercise_reader,lane="U58-reader-probe",validate_image=u58.validate,session_type=u58.u55.u54.u53.u50.Session)
