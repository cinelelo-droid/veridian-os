import sys
sys.path.insert(0,'/workspace/veridian-os/tools')
import importlib
current=importlib.import_module('run-u59-tcg')
current.base.diagnose=current.u55.u54.u53.u50.diagnose
current.base.main(build_image=current.build,drive=current.exercise_workspace,lane='U59',description=current.__doc__,validate_image=current.validate,session_type=current.u55.u54.u53.u50.Session)
