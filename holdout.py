"""Additional cases using the same evaluation and timing rules as benchmark.py."""
import benchmark as b
b.CASES=[
 ("Math / nesting","Calculate (47 + 13) * 18 / 9",r"120(?:\.0+)?"),
 ("General / distance","Convert 5 miles to ft", r"26400(?:\.0+)?(?:\s*(?:feet|ft))?"),
 ("Code / Python","What does this Python code print? Output only.\nprint(len(set([1,3,1,2,1])))",r"3"),
 ("Code / Javascript","What does this JavaScript function return for f(5)? Respond with only the number.\nfunction f(n) {return n % 2 === 0 ? n : n+1;}",r"6"),
 ("Code / repair","Fix the Python function below by giving only the corrected return expression with no return keyword. It must double x.\ndef double(x): return x + 2",r"(?:x\s*\*\s*2|2\s*\*\s*x|x\s*\+\s*x|x\s*<<\s*1)"),
 ("Code / SQL","Write a SQL query selecting only the column nick from users. No alias or where clause. Only return SQL.",r"select\s+nick\s+from\s+users\s*;?"),
 ("Logic / implication","Logic puzzle. No teal tiles are heavy. This tile is heavy. Can it be teal? Only yes or no.",r"no"),
 ("Logic / remainder","There are 23 apples split evenly between four people with no cutting. How many apples remain? Answer only with a number.",r"3"),
 ("Logic / time","It is 09:40. A meeting starts in 50 minutes. Reply with just the time in HH:MM format.",r"10:30"),
 ("General / JSON","Rewrite 'town is Paris, score is 3' as an object with keys town and score. Output only JSON.",{"town":"Paris","score":3}),
 ("General / sorting","Sort these words in alphabetical order. Reply only with the words, comma separated. olive, grape, kiwi",r"grape,\s*kiwi,\s*olive"),
 ("General / notes","Summarize these notes as just the first name of the person who will ship the parcel. Anna buys stamps. Becky ships the parcel. Rose keeps receipts.",r"becky"),
]
b.EXACT={k for k,_,_ in b.CASES[:2]}
if __name__ == "__main__":
    b.main()
