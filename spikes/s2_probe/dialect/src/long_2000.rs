//! One function of about 2000 lines, with branches, indices and floats.
#[inline(never)]
fn long(x: &[f64; 16], state: &mut [f64; 16]) -> f64 {
    let mut sum = 0.0;
    let v0 = x[0] * 0.5 + state[3];
    if v0 > sum {
        sum += v0 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v1 = x[1] * 1.5 + state[10];
    if v1 > sum {
        sum += v1 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v2 = x[2] * 2.5 + state[1];
    if v2 > sum {
        sum += v2 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v3 = x[3] * 3.5 + state[8];
    if v3 > sum {
        sum += v3 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v4 = x[4] * 4.5 + state[15];
    if v4 > sum {
        sum += v4 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v5 = x[5] * 5.5 + state[6];
    if v5 > sum {
        sum += v5 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v6 = x[6] * 6.5 + state[13];
    if v6 > sum {
        sum += v6 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v7 = x[7] * 7.5 + state[4];
    if v7 > sum {
        sum += v7 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v8 = x[8] * 8.5 + state[11];
    if v8 > sum {
        sum += v8 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v9 = x[9] * 0.5 + state[2];
    if v9 > sum {
        sum += v9 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v10 = x[10] * 1.5 + state[9];
    if v10 > sum {
        sum += v10 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v11 = x[11] * 2.5 + state[0];
    if v11 > sum {
        sum += v11 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v12 = x[12] * 3.5 + state[7];
    if v12 > sum {
        sum += v12 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v13 = x[13] * 4.5 + state[14];
    if v13 > sum {
        sum += v13 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v14 = x[14] * 5.5 + state[5];
    if v14 > sum {
        sum += v14 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v15 = x[15] * 6.5 + state[12];
    if v15 > sum {
        sum += v15 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v16 = x[0] * 7.5 + state[3];
    if v16 > sum {
        sum += v16 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v17 = x[1] * 8.5 + state[10];
    if v17 > sum {
        sum += v17 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v18 = x[2] * 0.5 + state[1];
    if v18 > sum {
        sum += v18 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v19 = x[3] * 1.5 + state[8];
    if v19 > sum {
        sum += v19 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v20 = x[4] * 2.5 + state[15];
    if v20 > sum {
        sum += v20 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v21 = x[5] * 3.5 + state[6];
    if v21 > sum {
        sum += v21 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v22 = x[6] * 4.5 + state[13];
    if v22 > sum {
        sum += v22 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v23 = x[7] * 5.5 + state[4];
    if v23 > sum {
        sum += v23 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v24 = x[8] * 6.5 + state[11];
    if v24 > sum {
        sum += v24 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v25 = x[9] * 7.5 + state[2];
    if v25 > sum {
        sum += v25 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v26 = x[10] * 8.5 + state[9];
    if v26 > sum {
        sum += v26 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v27 = x[11] * 0.5 + state[0];
    if v27 > sum {
        sum += v27 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v28 = x[12] * 1.5 + state[7];
    if v28 > sum {
        sum += v28 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v29 = x[13] * 2.5 + state[14];
    if v29 > sum {
        sum += v29 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v30 = x[14] * 3.5 + state[5];
    if v30 > sum {
        sum += v30 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v31 = x[15] * 4.5 + state[12];
    if v31 > sum {
        sum += v31 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v32 = x[0] * 5.5 + state[3];
    if v32 > sum {
        sum += v32 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v33 = x[1] * 6.5 + state[10];
    if v33 > sum {
        sum += v33 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v34 = x[2] * 7.5 + state[1];
    if v34 > sum {
        sum += v34 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v35 = x[3] * 8.5 + state[8];
    if v35 > sum {
        sum += v35 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v36 = x[4] * 0.5 + state[15];
    if v36 > sum {
        sum += v36 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v37 = x[5] * 1.5 + state[6];
    if v37 > sum {
        sum += v37 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v38 = x[6] * 2.5 + state[13];
    if v38 > sum {
        sum += v38 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v39 = x[7] * 3.5 + state[4];
    if v39 > sum {
        sum += v39 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v40 = x[8] * 4.5 + state[11];
    if v40 > sum {
        sum += v40 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v41 = x[9] * 5.5 + state[2];
    if v41 > sum {
        sum += v41 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v42 = x[10] * 6.5 + state[9];
    if v42 > sum {
        sum += v42 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v43 = x[11] * 7.5 + state[0];
    if v43 > sum {
        sum += v43 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v44 = x[12] * 8.5 + state[7];
    if v44 > sum {
        sum += v44 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v45 = x[13] * 0.5 + state[14];
    if v45 > sum {
        sum += v45 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v46 = x[14] * 1.5 + state[5];
    if v46 > sum {
        sum += v46 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v47 = x[15] * 2.5 + state[12];
    if v47 > sum {
        sum += v47 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v48 = x[0] * 3.5 + state[3];
    if v48 > sum {
        sum += v48 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v49 = x[1] * 4.5 + state[10];
    if v49 > sum {
        sum += v49 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v50 = x[2] * 5.5 + state[1];
    if v50 > sum {
        sum += v50 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v51 = x[3] * 6.5 + state[8];
    if v51 > sum {
        sum += v51 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v52 = x[4] * 7.5 + state[15];
    if v52 > sum {
        sum += v52 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v53 = x[5] * 8.5 + state[6];
    if v53 > sum {
        sum += v53 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v54 = x[6] * 0.5 + state[13];
    if v54 > sum {
        sum += v54 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v55 = x[7] * 1.5 + state[4];
    if v55 > sum {
        sum += v55 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v56 = x[8] * 2.5 + state[11];
    if v56 > sum {
        sum += v56 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v57 = x[9] * 3.5 + state[2];
    if v57 > sum {
        sum += v57 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v58 = x[10] * 4.5 + state[9];
    if v58 > sum {
        sum += v58 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v59 = x[11] * 5.5 + state[0];
    if v59 > sum {
        sum += v59 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v60 = x[12] * 6.5 + state[7];
    if v60 > sum {
        sum += v60 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v61 = x[13] * 7.5 + state[14];
    if v61 > sum {
        sum += v61 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v62 = x[14] * 8.5 + state[5];
    if v62 > sum {
        sum += v62 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v63 = x[15] * 0.5 + state[12];
    if v63 > sum {
        sum += v63 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v64 = x[0] * 1.5 + state[3];
    if v64 > sum {
        sum += v64 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v65 = x[1] * 2.5 + state[10];
    if v65 > sum {
        sum += v65 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v66 = x[2] * 3.5 + state[1];
    if v66 > sum {
        sum += v66 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v67 = x[3] * 4.5 + state[8];
    if v67 > sum {
        sum += v67 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v68 = x[4] * 5.5 + state[15];
    if v68 > sum {
        sum += v68 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v69 = x[5] * 6.5 + state[6];
    if v69 > sum {
        sum += v69 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v70 = x[6] * 7.5 + state[13];
    if v70 > sum {
        sum += v70 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v71 = x[7] * 8.5 + state[4];
    if v71 > sum {
        sum += v71 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v72 = x[8] * 0.5 + state[11];
    if v72 > sum {
        sum += v72 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v73 = x[9] * 1.5 + state[2];
    if v73 > sum {
        sum += v73 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v74 = x[10] * 2.5 + state[9];
    if v74 > sum {
        sum += v74 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v75 = x[11] * 3.5 + state[0];
    if v75 > sum {
        sum += v75 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v76 = x[12] * 4.5 + state[7];
    if v76 > sum {
        sum += v76 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v77 = x[13] * 5.5 + state[14];
    if v77 > sum {
        sum += v77 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v78 = x[14] * 6.5 + state[5];
    if v78 > sum {
        sum += v78 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v79 = x[15] * 7.5 + state[12];
    if v79 > sum {
        sum += v79 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v80 = x[0] * 8.5 + state[3];
    if v80 > sum {
        sum += v80 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v81 = x[1] * 0.5 + state[10];
    if v81 > sum {
        sum += v81 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v82 = x[2] * 1.5 + state[1];
    if v82 > sum {
        sum += v82 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v83 = x[3] * 2.5 + state[8];
    if v83 > sum {
        sum += v83 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v84 = x[4] * 3.5 + state[15];
    if v84 > sum {
        sum += v84 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v85 = x[5] * 4.5 + state[6];
    if v85 > sum {
        sum += v85 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v86 = x[6] * 5.5 + state[13];
    if v86 > sum {
        sum += v86 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v87 = x[7] * 6.5 + state[4];
    if v87 > sum {
        sum += v87 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v88 = x[8] * 7.5 + state[11];
    if v88 > sum {
        sum += v88 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v89 = x[9] * 8.5 + state[2];
    if v89 > sum {
        sum += v89 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v90 = x[10] * 0.5 + state[9];
    if v90 > sum {
        sum += v90 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v91 = x[11] * 1.5 + state[0];
    if v91 > sum {
        sum += v91 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v92 = x[12] * 2.5 + state[7];
    if v92 > sum {
        sum += v92 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v93 = x[13] * 3.5 + state[14];
    if v93 > sum {
        sum += v93 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v94 = x[14] * 4.5 + state[5];
    if v94 > sum {
        sum += v94 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v95 = x[15] * 5.5 + state[12];
    if v95 > sum {
        sum += v95 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v96 = x[0] * 6.5 + state[3];
    if v96 > sum {
        sum += v96 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v97 = x[1] * 7.5 + state[10];
    if v97 > sum {
        sum += v97 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v98 = x[2] * 8.5 + state[1];
    if v98 > sum {
        sum += v98 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v99 = x[3] * 0.5 + state[8];
    if v99 > sum {
        sum += v99 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v100 = x[4] * 1.5 + state[15];
    if v100 > sum {
        sum += v100 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v101 = x[5] * 2.5 + state[6];
    if v101 > sum {
        sum += v101 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v102 = x[6] * 3.5 + state[13];
    if v102 > sum {
        sum += v102 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v103 = x[7] * 4.5 + state[4];
    if v103 > sum {
        sum += v103 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v104 = x[8] * 5.5 + state[11];
    if v104 > sum {
        sum += v104 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v105 = x[9] * 6.5 + state[2];
    if v105 > sum {
        sum += v105 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v106 = x[10] * 7.5 + state[9];
    if v106 > sum {
        sum += v106 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v107 = x[11] * 8.5 + state[0];
    if v107 > sum {
        sum += v107 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v108 = x[12] * 0.5 + state[7];
    if v108 > sum {
        sum += v108 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v109 = x[13] * 1.5 + state[14];
    if v109 > sum {
        sum += v109 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v110 = x[14] * 2.5 + state[5];
    if v110 > sum {
        sum += v110 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v111 = x[15] * 3.5 + state[12];
    if v111 > sum {
        sum += v111 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v112 = x[0] * 4.5 + state[3];
    if v112 > sum {
        sum += v112 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v113 = x[1] * 5.5 + state[10];
    if v113 > sum {
        sum += v113 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v114 = x[2] * 6.5 + state[1];
    if v114 > sum {
        sum += v114 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v115 = x[3] * 7.5 + state[8];
    if v115 > sum {
        sum += v115 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v116 = x[4] * 8.5 + state[15];
    if v116 > sum {
        sum += v116 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v117 = x[5] * 0.5 + state[6];
    if v117 > sum {
        sum += v117 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v118 = x[6] * 1.5 + state[13];
    if v118 > sum {
        sum += v118 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v119 = x[7] * 2.5 + state[4];
    if v119 > sum {
        sum += v119 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v120 = x[8] * 3.5 + state[11];
    if v120 > sum {
        sum += v120 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v121 = x[9] * 4.5 + state[2];
    if v121 > sum {
        sum += v121 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v122 = x[10] * 5.5 + state[9];
    if v122 > sum {
        sum += v122 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v123 = x[11] * 6.5 + state[0];
    if v123 > sum {
        sum += v123 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v124 = x[12] * 7.5 + state[7];
    if v124 > sum {
        sum += v124 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v125 = x[13] * 8.5 + state[14];
    if v125 > sum {
        sum += v125 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v126 = x[14] * 0.5 + state[5];
    if v126 > sum {
        sum += v126 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v127 = x[15] * 1.5 + state[12];
    if v127 > sum {
        sum += v127 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v128 = x[0] * 2.5 + state[3];
    if v128 > sum {
        sum += v128 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v129 = x[1] * 3.5 + state[10];
    if v129 > sum {
        sum += v129 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v130 = x[2] * 4.5 + state[1];
    if v130 > sum {
        sum += v130 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v131 = x[3] * 5.5 + state[8];
    if v131 > sum {
        sum += v131 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v132 = x[4] * 6.5 + state[15];
    if v132 > sum {
        sum += v132 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v133 = x[5] * 7.5 + state[6];
    if v133 > sum {
        sum += v133 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v134 = x[6] * 8.5 + state[13];
    if v134 > sum {
        sum += v134 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v135 = x[7] * 0.5 + state[4];
    if v135 > sum {
        sum += v135 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v136 = x[8] * 1.5 + state[11];
    if v136 > sum {
        sum += v136 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v137 = x[9] * 2.5 + state[2];
    if v137 > sum {
        sum += v137 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v138 = x[10] * 3.5 + state[9];
    if v138 > sum {
        sum += v138 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v139 = x[11] * 4.5 + state[0];
    if v139 > sum {
        sum += v139 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v140 = x[12] * 5.5 + state[7];
    if v140 > sum {
        sum += v140 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v141 = x[13] * 6.5 + state[14];
    if v141 > sum {
        sum += v141 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v142 = x[14] * 7.5 + state[5];
    if v142 > sum {
        sum += v142 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v143 = x[15] * 8.5 + state[12];
    if v143 > sum {
        sum += v143 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v144 = x[0] * 0.5 + state[3];
    if v144 > sum {
        sum += v144 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v145 = x[1] * 1.5 + state[10];
    if v145 > sum {
        sum += v145 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v146 = x[2] * 2.5 + state[1];
    if v146 > sum {
        sum += v146 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v147 = x[3] * 3.5 + state[8];
    if v147 > sum {
        sum += v147 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v148 = x[4] * 4.5 + state[15];
    if v148 > sum {
        sum += v148 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v149 = x[5] * 5.5 + state[6];
    if v149 > sum {
        sum += v149 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v150 = x[6] * 6.5 + state[13];
    if v150 > sum {
        sum += v150 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v151 = x[7] * 7.5 + state[4];
    if v151 > sum {
        sum += v151 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v152 = x[8] * 8.5 + state[11];
    if v152 > sum {
        sum += v152 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v153 = x[9] * 0.5 + state[2];
    if v153 > sum {
        sum += v153 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v154 = x[10] * 1.5 + state[9];
    if v154 > sum {
        sum += v154 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v155 = x[11] * 2.5 + state[0];
    if v155 > sum {
        sum += v155 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v156 = x[12] * 3.5 + state[7];
    if v156 > sum {
        sum += v156 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v157 = x[13] * 4.5 + state[14];
    if v157 > sum {
        sum += v157 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v158 = x[14] * 5.5 + state[5];
    if v158 > sum {
        sum += v158 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v159 = x[15] * 6.5 + state[12];
    if v159 > sum {
        sum += v159 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v160 = x[0] * 7.5 + state[3];
    if v160 > sum {
        sum += v160 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v161 = x[1] * 8.5 + state[10];
    if v161 > sum {
        sum += v161 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v162 = x[2] * 0.5 + state[1];
    if v162 > sum {
        sum += v162 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v163 = x[3] * 1.5 + state[8];
    if v163 > sum {
        sum += v163 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v164 = x[4] * 2.5 + state[15];
    if v164 > sum {
        sum += v164 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v165 = x[5] * 3.5 + state[6];
    if v165 > sum {
        sum += v165 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v166 = x[6] * 4.5 + state[13];
    if v166 > sum {
        sum += v166 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v167 = x[7] * 5.5 + state[4];
    if v167 > sum {
        sum += v167 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v168 = x[8] * 6.5 + state[11];
    if v168 > sum {
        sum += v168 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v169 = x[9] * 7.5 + state[2];
    if v169 > sum {
        sum += v169 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v170 = x[10] * 8.5 + state[9];
    if v170 > sum {
        sum += v170 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v171 = x[11] * 0.5 + state[0];
    if v171 > sum {
        sum += v171 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v172 = x[12] * 1.5 + state[7];
    if v172 > sum {
        sum += v172 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v173 = x[13] * 2.5 + state[14];
    if v173 > sum {
        sum += v173 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v174 = x[14] * 3.5 + state[5];
    if v174 > sum {
        sum += v174 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v175 = x[15] * 4.5 + state[12];
    if v175 > sum {
        sum += v175 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v176 = x[0] * 5.5 + state[3];
    if v176 > sum {
        sum += v176 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v177 = x[1] * 6.5 + state[10];
    if v177 > sum {
        sum += v177 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v178 = x[2] * 7.5 + state[1];
    if v178 > sum {
        sum += v178 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v179 = x[3] * 8.5 + state[8];
    if v179 > sum {
        sum += v179 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v180 = x[4] * 0.5 + state[15];
    if v180 > sum {
        sum += v180 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v181 = x[5] * 1.5 + state[6];
    if v181 > sum {
        sum += v181 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v182 = x[6] * 2.5 + state[13];
    if v182 > sum {
        sum += v182 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v183 = x[7] * 3.5 + state[4];
    if v183 > sum {
        sum += v183 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v184 = x[8] * 4.5 + state[11];
    if v184 > sum {
        sum += v184 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v185 = x[9] * 5.5 + state[2];
    if v185 > sum {
        sum += v185 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v186 = x[10] * 6.5 + state[9];
    if v186 > sum {
        sum += v186 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v187 = x[11] * 7.5 + state[0];
    if v187 > sum {
        sum += v187 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v188 = x[12] * 8.5 + state[7];
    if v188 > sum {
        sum += v188 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v189 = x[13] * 0.5 + state[14];
    if v189 > sum {
        sum += v189 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v190 = x[14] * 1.5 + state[5];
    if v190 > sum {
        sum += v190 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v191 = x[15] * 2.5 + state[12];
    if v191 > sum {
        sum += v191 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v192 = x[0] * 3.5 + state[3];
    if v192 > sum {
        sum += v192 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v193 = x[1] * 4.5 + state[10];
    if v193 > sum {
        sum += v193 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v194 = x[2] * 5.5 + state[1];
    if v194 > sum {
        sum += v194 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v195 = x[3] * 6.5 + state[8];
    if v195 > sum {
        sum += v195 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v196 = x[4] * 7.5 + state[15];
    if v196 > sum {
        sum += v196 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v197 = x[5] * 8.5 + state[6];
    if v197 > sum {
        sum += v197 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v198 = x[6] * 0.5 + state[13];
    if v198 > sum {
        sum += v198 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v199 = x[7] * 1.5 + state[4];
    if v199 > sum {
        sum += v199 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v200 = x[8] * 2.5 + state[11];
    if v200 > sum {
        sum += v200 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v201 = x[9] * 3.5 + state[2];
    if v201 > sum {
        sum += v201 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v202 = x[10] * 4.5 + state[9];
    if v202 > sum {
        sum += v202 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v203 = x[11] * 5.5 + state[0];
    if v203 > sum {
        sum += v203 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v204 = x[12] * 6.5 + state[7];
    if v204 > sum {
        sum += v204 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v205 = x[13] * 7.5 + state[14];
    if v205 > sum {
        sum += v205 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v206 = x[14] * 8.5 + state[5];
    if v206 > sum {
        sum += v206 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v207 = x[15] * 0.5 + state[12];
    if v207 > sum {
        sum += v207 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v208 = x[0] * 1.5 + state[3];
    if v208 > sum {
        sum += v208 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v209 = x[1] * 2.5 + state[10];
    if v209 > sum {
        sum += v209 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v210 = x[2] * 3.5 + state[1];
    if v210 > sum {
        sum += v210 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v211 = x[3] * 4.5 + state[8];
    if v211 > sum {
        sum += v211 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v212 = x[4] * 5.5 + state[15];
    if v212 > sum {
        sum += v212 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v213 = x[5] * 6.5 + state[6];
    if v213 > sum {
        sum += v213 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v214 = x[6] * 7.5 + state[13];
    if v214 > sum {
        sum += v214 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v215 = x[7] * 8.5 + state[4];
    if v215 > sum {
        sum += v215 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v216 = x[8] * 0.5 + state[11];
    if v216 > sum {
        sum += v216 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v217 = x[9] * 1.5 + state[2];
    if v217 > sum {
        sum += v217 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v218 = x[10] * 2.5 + state[9];
    if v218 > sum {
        sum += v218 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v219 = x[11] * 3.5 + state[0];
    if v219 > sum {
        sum += v219 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v220 = x[12] * 4.5 + state[7];
    if v220 > sum {
        sum += v220 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v221 = x[13] * 5.5 + state[14];
    if v221 > sum {
        sum += v221 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v222 = x[14] * 6.5 + state[5];
    if v222 > sum {
        sum += v222 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v223 = x[15] * 7.5 + state[12];
    if v223 > sum {
        sum += v223 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v224 = x[0] * 8.5 + state[3];
    if v224 > sum {
        sum += v224 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v225 = x[1] * 0.5 + state[10];
    if v225 > sum {
        sum += v225 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v226 = x[2] * 1.5 + state[1];
    if v226 > sum {
        sum += v226 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v227 = x[3] * 2.5 + state[8];
    if v227 > sum {
        sum += v227 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v228 = x[4] * 3.5 + state[15];
    if v228 > sum {
        sum += v228 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v229 = x[5] * 4.5 + state[6];
    if v229 > sum {
        sum += v229 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v230 = x[6] * 5.5 + state[13];
    if v230 > sum {
        sum += v230 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v231 = x[7] * 6.5 + state[4];
    if v231 > sum {
        sum += v231 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v232 = x[8] * 7.5 + state[11];
    if v232 > sum {
        sum += v232 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v233 = x[9] * 8.5 + state[2];
    if v233 > sum {
        sum += v233 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v234 = x[10] * 0.5 + state[9];
    if v234 > sum {
        sum += v234 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v235 = x[11] * 1.5 + state[0];
    if v235 > sum {
        sum += v235 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v236 = x[12] * 2.5 + state[7];
    if v236 > sum {
        sum += v236 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v237 = x[13] * 3.5 + state[14];
    if v237 > sum {
        sum += v237 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v238 = x[14] * 4.5 + state[5];
    if v238 > sum {
        sum += v238 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v239 = x[15] * 5.5 + state[12];
    if v239 > sum {
        sum += v239 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v240 = x[0] * 6.5 + state[3];
    if v240 > sum {
        sum += v240 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v241 = x[1] * 7.5 + state[10];
    if v241 > sum {
        sum += v241 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v242 = x[2] * 8.5 + state[1];
    if v242 > sum {
        sum += v242 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v243 = x[3] * 0.5 + state[8];
    if v243 > sum {
        sum += v243 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v244 = x[4] * 1.5 + state[15];
    if v244 > sum {
        sum += v244 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v245 = x[5] * 2.5 + state[6];
    if v245 > sum {
        sum += v245 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v246 = x[6] * 3.5 + state[13];
    if v246 > sum {
        sum += v246 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v247 = x[7] * 4.5 + state[4];
    if v247 > sum {
        sum += v247 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v248 = x[8] * 5.5 + state[11];
    if v248 > sum {
        sum += v248 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v249 = x[9] * 6.5 + state[2];
    if v249 > sum {
        sum += v249 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v250 = x[10] * 7.5 + state[9];
    if v250 > sum {
        sum += v250 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v251 = x[11] * 8.5 + state[0];
    if v251 > sum {
        sum += v251 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v252 = x[12] * 0.5 + state[7];
    if v252 > sum {
        sum += v252 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v253 = x[13] * 1.5 + state[14];
    if v253 > sum {
        sum += v253 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v254 = x[14] * 2.5 + state[5];
    if v254 > sum {
        sum += v254 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v255 = x[15] * 3.5 + state[12];
    if v255 > sum {
        sum += v255 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v256 = x[0] * 4.5 + state[3];
    if v256 > sum {
        sum += v256 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v257 = x[1] * 5.5 + state[10];
    if v257 > sum {
        sum += v257 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v258 = x[2] * 6.5 + state[1];
    if v258 > sum {
        sum += v258 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v259 = x[3] * 7.5 + state[8];
    if v259 > sum {
        sum += v259 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v260 = x[4] * 8.5 + state[15];
    if v260 > sum {
        sum += v260 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v261 = x[5] * 0.5 + state[6];
    if v261 > sum {
        sum += v261 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v262 = x[6] * 1.5 + state[13];
    if v262 > sum {
        sum += v262 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v263 = x[7] * 2.5 + state[4];
    if v263 > sum {
        sum += v263 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v264 = x[8] * 3.5 + state[11];
    if v264 > sum {
        sum += v264 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v265 = x[9] * 4.5 + state[2];
    if v265 > sum {
        sum += v265 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v266 = x[10] * 5.5 + state[9];
    if v266 > sum {
        sum += v266 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v267 = x[11] * 6.5 + state[0];
    if v267 > sum {
        sum += v267 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v268 = x[12] * 7.5 + state[7];
    if v268 > sum {
        sum += v268 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v269 = x[13] * 8.5 + state[14];
    if v269 > sum {
        sum += v269 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    let v270 = x[14] * 0.5 + state[5];
    if v270 > sum {
        sum += v270 * 0.25;
        state[7] = sum - x[5];
    } else {
        sum -= 0.5;
    }
    let v271 = x[15] * 1.5 + state[12];
    if v271 > sum {
        sum += v271 * 0.25;
        state[12] = sum - x[12];
    } else {
        sum -= 0.5;
    }
    let v272 = x[0] * 2.5 + state[3];
    if v272 > sum {
        sum += v272 * 0.25;
        state[1] = sum - x[3];
    } else {
        sum -= 0.5;
    }
    let v273 = x[1] * 3.5 + state[10];
    if v273 > sum {
        sum += v273 * 0.25;
        state[6] = sum - x[10];
    } else {
        sum -= 0.5;
    }
    let v274 = x[2] * 4.5 + state[1];
    if v274 > sum {
        sum += v274 * 0.25;
        state[11] = sum - x[1];
    } else {
        sum -= 0.5;
    }
    let v275 = x[3] * 5.5 + state[8];
    if v275 > sum {
        sum += v275 * 0.25;
        state[0] = sum - x[8];
    } else {
        sum -= 0.5;
    }
    let v276 = x[4] * 6.5 + state[15];
    if v276 > sum {
        sum += v276 * 0.25;
        state[5] = sum - x[15];
    } else {
        sum -= 0.5;
    }
    let v277 = x[5] * 7.5 + state[6];
    if v277 > sum {
        sum += v277 * 0.25;
        state[10] = sum - x[6];
    } else {
        sum -= 0.5;
    }
    let v278 = x[6] * 8.5 + state[13];
    if v278 > sum {
        sum += v278 * 0.25;
        state[15] = sum - x[13];
    } else {
        sum -= 0.5;
    }
    let v279 = x[7] * 0.5 + state[4];
    if v279 > sum {
        sum += v279 * 0.25;
        state[4] = sum - x[4];
    } else {
        sum -= 0.5;
    }
    let v280 = x[8] * 1.5 + state[11];
    if v280 > sum {
        sum += v280 * 0.25;
        state[9] = sum - x[11];
    } else {
        sum -= 0.5;
    }
    let v281 = x[9] * 2.5 + state[2];
    if v281 > sum {
        sum += v281 * 0.25;
        state[14] = sum - x[2];
    } else {
        sum -= 0.5;
    }
    let v282 = x[10] * 3.5 + state[9];
    if v282 > sum {
        sum += v282 * 0.25;
        state[3] = sum - x[9];
    } else {
        sum -= 0.5;
    }
    let v283 = x[11] * 4.5 + state[0];
    if v283 > sum {
        sum += v283 * 0.25;
        state[8] = sum - x[0];
    } else {
        sum -= 0.5;
    }
    let v284 = x[12] * 5.5 + state[7];
    if v284 > sum {
        sum += v284 * 0.25;
        state[13] = sum - x[7];
    } else {
        sum -= 0.5;
    }
    let v285 = x[13] * 6.5 + state[14];
    if v285 > sum {
        sum += v285 * 0.25;
        state[2] = sum - x[14];
    } else {
        sum -= 0.5;
    }
    sum
}
fn main() {
    let mut state = [1.0; 16];
    let x = [0.5; 16];
    println!("{} {}", long(&x, &mut state), state[3]);
}
